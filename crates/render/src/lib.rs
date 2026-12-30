#![forbid(unsafe_code)]

pub mod atlas;
mod canvas;
mod capture;
mod compose;
mod damage;
mod device;
pub mod filter;
mod gpu_timer;
#[cfg(not(target_family = "wasm"))]
mod headless;
mod instance;
mod lamps;
mod lighting;
mod loss;
mod passes;
mod prepare;
mod quad;
mod relief;
mod retained;
mod scene;
mod setup;
mod silhouettes;
mod stretch;
mod upload;
mod zoom_proxy;

use atlas::Atlas;
pub use atlas::{Region, TexRect};

pub use atlas::premultiply;
pub use canvas::Redraw;
pub use capture::{CaptureScene, CaptureSurface, Pixels, Readback};
use compose::Compositor;
pub use compose::{AvatarVolume, ComposeKind, Composite, GlowFilter, OuterGlow};
pub use device::{Hardware, Lights, device_request, instance_request, least_limits, settled};
use filter::FilterTable;
pub use filter::{ColorMatrix, Filter, InnerGlow};
pub use gpu_timer::Timing;
#[cfg(not(target_family = "wasm"))]
pub use headless::{headless, headless_alone, headless_named, headless_on};
pub(crate) use instance::{Globals, Instance};
use lighting::{LightPass, Staged};
pub use lamps::{Lamp, MOST_LAMPS, Opening};
pub use lighting::{Grade, Lighting, Projection, Surface};
pub use relief::{Relief, ReliefGrid};
use prepare::{Batch, SceneCut, Shown};
pub use quad::{Blend, Clip, DrawList, FilterId, Garment, Quad, ZoomProxy, intern};
pub use retained::Retained;
use scene::ScenePass;
pub use silhouettes::{Caster, MOST_CASTERS, Shape};
pub use scene::{Darkness, Scene, SceneFilter, Spotlight};
use upload::Instances;
pub use stretch::Magnification;

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub atlas: Atlas,
    pub format: wgpu::TextureFormat,
    loss: loss::Loss,
    normal: wgpu::RenderPipeline,
    darken: wgpu::RenderPipeline,
    multiply: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    filters: wgpu::Buffer,
    filter_table: FilterTable,
    globals_bg: wgpu::BindGroup,
    instances: Instances,
    written_globals: Option<Globals>,
    staging: Vec<Instance>,
    batches: Vec<Batch>,
    shown_staging: Vec<Instance>,
    shown_batches: Vec<Batch>,
    shown_proxy_batches: Vec<Batch>,
    shown: Option<Shown>,
    composite_at: Option<usize>,
    scene_cut: Option<SceneCut>,
    white: TexRect,
    redraw: Redraw,
    canvas: canvas::Canvas,
    stretch: stretch::Stretch,
    timer: Option<gpu_timer::GpuTimer>,
    timing: Timing,
    compositor: Compositor,
    capture: capture::CapturePass,
    proxy: zoom_proxy::ZoomProxyPass,
    scene: ScenePass,
    globals_layout: wgpu::BindGroupLayout,
    lighting: Option<LightPass>,
    staged: Staged,
    shown_staged: Staged,
    proxy_batches: Vec<Batch>,
}

impl Renderer {
    pub fn white(&self) -> TexRect {
        self.white
    }

    pub fn solid(&self, origin: [f32; 2], axis_x: [f32; 2], axis_y: [f32; 2], rgb: u32, alpha: u8) -> Quad {
        Quad {
            origin,
            axis_x,
            axis_y,
            tex: self.white,
            repeat: [1.0, 1.0],
            offset: [0.0, 0.0],
            color: [0; 4],
            add: [0; 3],
            clip: Clip::None,
            greyscale: false,
            halved: false,
            blend: Blend::Normal,
            filter: None,
            opacity: 1.0,
            garment: Garment::default(),
        }
        .tint(rgb, alpha)
    }

    pub fn upload(&mut self, w: u32, h: u32, premultiplied_rgba: &[u8]) -> Option<Region> {
        self.atlas.insert(&self.device, &self.queue, w, h, premultiplied_rgba)
    }

    pub fn compose(&mut self, job: &Composite) -> Option<Region> {
        self.compositor.run(&self.device, &self.queue, &mut self.atlas, job)
    }

    pub fn shape_avatars(&mut self, volume: AvatarVolume) {
        self.compositor.avatar_volume = volume;
    }

    pub fn free(&mut self, region: Region) {
        self.atlas.remove(region);
    }

    pub fn render(&mut self, target: &wgpu::TextureView, size: (u32, u32), zoom: impl Into<Magnification>, list: &DrawList) {
        self.prepare(size, zoom, list);
        self.draw(target);
    }

    pub fn invalidate(&mut self) {
        self.shown = None;
    }

    pub fn redraw_only(&mut self, redraw: Redraw) {
        self.redraw = redraw;
        self.canvas.release();
        self.invalidate();
    }

    pub fn last_draw_calls(&self) -> usize {
        match self.canvas.holds {
            Some(_) => self.canvas.runs.len(),
            None => self.batches.len() + self.proxy_batches.len(),
        }
    }

    pub fn gpu_ms(&self) -> Option<f32> {
        self.active_timer().and_then(|t| t.last_ms())
    }

    pub fn time_passes(&mut self, timing: Timing) {
        self.timing = timing;
    }

    fn active_timer(&self) -> Option<&gpu_timer::GpuTimer> {
        self.timer.as_ref().filter(|_| self.timing == Timing::On)
    }

    pub fn gpu_memory(&self) -> Option<u64> {
        self.device.generate_allocator_report().map(|r| r.total_reserved_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_proxy_at_half_scale_averages_each_two_by_two_block() {
        let Some(mut renderer) = headless() else { return };
        let pixels = [255, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 255, 255];
        let tex = renderer.upload(2, 2, &pixels).expect("upload").rect;
        let mut list = DrawList::default();
        list.push(Quad::sprite(tex, 2.0, 2.0, false));
        list.proxy = Some(ZoomProxy { quads: 0..1, pivot: [0.0, 0.0], scale: 0.5 });
        let rgba = renderer.render_to_rgba((4, 4), 1, &list);
        let at = |x: usize, y: usize| &rgba[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        let px = at(1, 1);
        assert!(px.iter().zip([128u8, 128, 128, 255]).all(|(&a, b)| a.abs_diff(b) <= 1), "{px:?}");
        assert_eq!(at(0, 0), &[0, 0, 0, 255]);
    }

    fn scene(renderer: &Renderer, filter: SceneFilter) -> DrawList {
        let mut list = DrawList::default();
        let solid = |x: f32, w: f32, rgb: u32| Quad::sprite(renderer.white(), x, 0.0, false).scaled(w, 32.0).tint(rgb, 255);
        list.push(solid(0.0, 16.0, 0xFFFFFF));
        list.push(solid(16.0, 16.0, 0x0000FF));
        list.scene.quads = 0..2;
        list.scene.filter = filter;
        list.push(solid(30.0, 2.0, 0x00FF00));
        list
    }

    fn pixel(rgba: &[u8], x: usize, y: usize) -> [u8; 3] {
        let at = (y * 32 + x) * 4;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    }

    #[test]
    fn a_scene_blur_mixes_the_room_and_leaves_the_overlay_sharp() {
        let Some(mut renderer) = headless() else { return };
        let list = scene(&renderer, SceneFilter { blur: 20.0, darkness: None, ..Default::default() });
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert_eq!(pixel(&rgba, 31, 16), [0, 255, 0]);
        let edge = pixel(&rgba, 16, 16);
        assert!((60..200).contains(&edge[0]), "{edge:?}");
        let slight = scene(&renderer, SceneFilter { blur: 0.4, darkness: None, ..Default::default() });
        let rgba = renderer.render_to_rgba((32, 32), 1, &slight);
        assert_eq!(pixel(&rgba, 4, 16), [255, 255, 255]);
    }

    #[test]
    fn darkness_keeps_the_spotlight_and_the_lit_quads() {
        let Some(mut renderer) = headless() else { return };
        let light = Spotlight { center: [8.0, 16.0], radii: [6.0, 6.0], inner: 224.0 };
        let filter = SceneFilter { blur: 0.0, darkness: Some(Darkness { opacity: 1.0, light: Some(light) }), ..Default::default() };
        let mut list = scene(&renderer, filter);
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert_eq!(pixel(&rgba, 8, 16), [255, 255, 255]);
        assert_eq!(pixel(&rgba, 20, 16), [0, 0, 0]);
        assert_eq!(pixel(&rgba, 31, 16), [0, 255, 0]);
        list.scene.lights = vec![0, 255];
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert_eq!(pixel(&rgba, 1, 1), [0, 0, 0]);
        assert_eq!(pixel(&rgba, 20, 16), [0, 0, 255]);
    }

    const FLAT: Projection = Projection { focus: [0.0; 3], at: [16.0, 0.0], axes: [[8.0, 4.0], [-8.0, 4.0], [0.0, -8.0]] };

    fn lit(ambient: f32) -> SceneFilter {
        SceneFilter { lighting: Some(Lighting { projection: FLAT, ambient: [ambient; 3], outside: [1.0; 3], halo: 0.0, contact: 0.0 }), ..Default::default() }
    }

    #[test]
    fn a_lamp_lights_the_floor_around_it_and_nothing_else() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, lit(0.25));
        list.quads[1].color = [255; 4];
        list.scene.surfaces = vec![Surface::floor([0.0; 3]); 2];
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert!(pixel(&rgba, 16, 16)[0].abs_diff(64) <= 1, "{:?}", pixel(&rgba, 16, 16));
        assert_eq!(pixel(&rgba, 31, 16), [0, 255, 0]);
        list.scene.lamps = vec![Lamp { at: [2.0, 2.0, 0.5], reach: 1.5, color: [0.8, 0.4, 0.0], shade: 1.0, own: 0, opening: None }];
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        let (under, far) = (pixel(&rgba, 16, 16), pixel(&rgba, 2, 2));
        assert!(under[0] > under[1] && under[1] > under[2] && under[0] > 150, "{under:?}");
        assert!(far[0].abs_diff(64) <= 1, "{far:?}");
        list.scene.surfaces[0] = Surface::UNLIT;
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert_eq!(pixel(&rgba, 4, 16), [255; 3]);
    }

    #[test]
    fn what_stands_between_a_lamp_and_the_floor_leaves_a_shadow() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, lit(0.1));
        list.quads[1].color = [255; 4];
        list.scene.surfaces = vec![Surface::floor([0.0; 3]); 2];
        list.scene.lamps = vec![Lamp { at: [3.5, 0.5, 0.6], reach: 8.0, color: [1.0; 3], shade: 1.0, own: 0, opening: None }];
        let lit = renderer.render_to_rgba((32, 32), 1, &list);
        let mut heights = vec![[0.0; 2]; 16 * 16];
        heights.iter_mut().enumerate().filter(|(at, _)| (6..9).contains(&(at % 16)) && at / 16 >= 4).for_each(|(_, height)| *height = [2.0; 2]);
        let grid = ReliefGrid { corner: [0.0; 2], cells_per_tile: 4.0, size: (16, 16) };
        let relief = Relief::new(grid, 0.0, 2.0, &heights);
        list.scene.relief = Some(std::sync::Arc::new(relief));
        let shaded = renderer.render_to_rgba((32, 32), 1, &list);
        let behind = |rgba: &[u8]| pixel(rgba, 5, 12)[0];
        assert!(behind(&shaded) + 20 < behind(&lit), "{} {}", behind(&shaded), behind(&lit));
    }

    #[test]
    fn a_window_leaves_its_shape_on_the_floor() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, lit(0.2));
        list.quads[1].color = [255; 4];
        list.scene.surfaces = vec![Surface::floor([0.0; 3]); 2];
        let opening = Opening { half: [0.5, 0.5], facing_x: true, drop: 0.62, pane: 0 };
        list.scene.lamps = vec![Lamp { at: [0.0, 1.0, 1.0], reach: 8.0, color: [0.6; 3], shade: 0.0, own: 0, opening: Some(opening) }];
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        let (inside, beside) = (pixel(&rgba, 20, 13)[0], pixel(&rgba, 4, 26)[0]);
        assert!(inside > beside + 60 && beside.abs_diff(51) <= 1, "{inside} {beside}");
    }

    #[test]
    fn a_body_casts_the_shape_of_its_drawing() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, lit(0.2));
        list.quads[1].color = [255; 4];
        list.quads.insert(2, Quad::sprite(renderer.white(), 15.0, 2.0, false).scaled(2.0, 6.0).tint(0x808080, 255));
        list.scene.quads = 0..3;
        list.scene.surfaces = vec![Surface::floor([0.0; 3]), Surface::floor([0.0; 3]), Surface::upright([1.0, 1.0, 0.0])];
        list.scene.lamps = vec![Lamp { at: [1.0, 0.0, 1.2], reach: 9.0, color: [1.0; 3], shade: 1.0, own: 0, opening: None }];
        let lit = renderer.render_to_rgba((32, 32), 1, &list);
        list.scene.casters = vec![Caster { at: [1.0, 1.0, 0.0], half_width: 0.1, shape: Shape::Body }];
        list.scene.casts = vec![0, 0, 1];
        let shaded = renderer.render_to_rgba((32, 32), 1, &list);
        let [behind, beside] = [(12, 10), (24, 10)].map(|(x, y)| pixel(&lit, x, y)[0].abs_diff(pixel(&shaded, x, y)[0]));
        assert!(behind > 15 && beside <= 1, "{behind} {beside}");
    }

    #[test]
    fn a_grade_paints_the_whole_room_and_leaves_the_overlay() {
        let Some(mut renderer) = headless() else { return };
        let grade = Grade { saturation: 0.0, ..Grade::default() };
        let list = scene(&renderer, SceneFilter { grade: Some(grade), ..Default::default() });
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        let blue = pixel(&rgba, 20, 16);
        assert!(blue[0].abs_diff(18) <= 1 && blue[0] == blue[2], "{blue:?}");
        assert_eq!((pixel(&rgba, 4, 16), pixel(&rgba, 31, 16)), ([255; 3], [0, 255, 0]));
    }

    #[test]
    fn a_blurred_room_behind_the_zoom_proxy_is_drawn_once() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, SceneFilter { blur: 20.0, darkness: None, ..Default::default() });
        list.proxy = Some(ZoomProxy { quads: 0..2, pivot: [0.0, 0.0], scale: 0.5 });
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        let edge = pixel(&rgba, 8, 8);
        assert!((40..220).contains(&edge[0]), "{edge:?}");
        assert!(pixel(&rgba, 28, 28).iter().all(|&v| v <= 2));
    }

    #[test]
    fn an_unchanged_frame_needs_no_new_draw() {
        let Some(mut renderer) = headless() else { return };
        let tex = renderer.upload(1, 1, &[255; 4]).expect("upload").rect;
        let mut list = DrawList::default();
        list.push(Quad::sprite(tex, 2.0, 2.0, false));
        assert!(renderer.prepare((8, 8), 1, &list));
        assert!(!renderer.prepare((8, 8), 1, &list));
        assert!(renderer.prepare((8, 9), 1, &list));
        list.quads[0].origin[0] = 3.0;
        assert!(renderer.prepare((8, 9), 1, &list));
        assert!(!renderer.prepare((8, 9), 1, &list));
        renderer.upload(1, 1, &[0; 4]).expect("upload");
        assert!(renderer.prepare((8, 9), 1, &list));
        renderer.invalidate();
        assert!(renderer.prepare((8, 9), 1, &list));
        assert!(!renderer.prepare((8, 9), 1, &list));
    }
}
