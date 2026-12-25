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
mod loss;
mod passes;
mod prepare;
mod quad;
mod retained;
mod scene;
mod setup;
mod stretch;
mod upload;
mod zoom_proxy;

use atlas::Atlas;
pub use atlas::{Region, TexRect};

pub use atlas::premultiply;
pub use canvas::Redraw;
pub use capture::{CaptureScene, CaptureSurface, Pixels, Readback};
use compose::Compositor;
pub use compose::{ComposeKind, Composite, GlowFilter, OuterGlow};
pub use device::{Hardware, device_request, instance_request, least_limits, settled};
use filter::FilterTable;
pub use filter::{ColorMatrix, Filter, InnerGlow};
pub use gpu_timer::Timing;
#[cfg(not(target_family = "wasm"))]
pub use headless::{headless, headless_alone, headless_on};
pub(crate) use instance::{Globals, Instance};
use prepare::{Batch, SceneCut, Shown};
pub use quad::{Blend, Clip, DrawList, FilterId, Quad, ZoomProxy, intern};
pub use retained::Retained;
use scene::ScenePass;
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
            blend: Blend::Normal,
            filter: None,
            opacity: 1.0,
        }
        .tint(rgb, alpha)
    }

    pub fn upload(&mut self, w: u32, h: u32, premultiplied_rgba: &[u8]) -> Option<Region> {
        self.atlas.insert(&self.device, &self.queue, w, h, premultiplied_rgba)
    }

    pub fn compose(&mut self, job: &Composite) -> Option<Region> {
        let page_size = self.atlas.page_size;
        self.compositor.run(&self.device, &self.queue, &mut self.atlas, page_size, job)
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
        let list = scene(&renderer, SceneFilter { blur: 20.0, darkness: None });
        let rgba = renderer.render_to_rgba((32, 32), 1, &list);
        assert_eq!(pixel(&rgba, 31, 16), [0, 255, 0]);
        let edge = pixel(&rgba, 16, 16);
        assert!((60..200).contains(&edge[0]), "{edge:?}");
        let slight = scene(&renderer, SceneFilter { blur: 0.4, darkness: None });
        let rgba = renderer.render_to_rgba((32, 32), 1, &slight);
        assert_eq!(pixel(&rgba, 4, 16), [255, 255, 255]);
    }

    #[test]
    fn darkness_keeps_the_spotlight_and_the_lit_quads() {
        let Some(mut renderer) = headless() else { return };
        let light = Spotlight { center: [8.0, 16.0], radii: [6.0, 6.0], inner: 224.0 };
        let filter = SceneFilter { blur: 0.0, darkness: Some(Darkness { opacity: 1.0, light: Some(light) }) };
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

    #[test]
    fn a_blurred_room_behind_the_zoom_proxy_is_drawn_once() {
        let Some(mut renderer) = headless() else { return };
        let mut list = scene(&renderer, SceneFilter { blur: 20.0, darkness: None });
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
