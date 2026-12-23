use std::ops::Range;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use crate::atlas::{Region, TexRect};
use crate::filter::FilterTable;
use crate::quad::{Blend, DrawList};
use crate::{Globals, Instance, Renderer};

pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PIXEL_BYTES: u32 = 4;
const ROW_ALIGNMENT: u32 = 256;
const FIRST_INSTANCES: u64 = 1024;

pub(crate) struct CaptureBlend {
    blend: Blend,
    pub(crate) state: wgpu::BlendState,
    pub(crate) fragment: &'static str,
}

const fn opaque_target(src_factor: wgpu::BlendFactor, dst_factor: wgpu::BlendFactor, operation: wgpu::BlendOperation) -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor, dst_factor, operation },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) const BLENDS: [CaptureBlend; 4] = [
    CaptureBlend { blend: Blend::Normal, state: wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, fragment: "fs_main" },
    CaptureBlend {
        blend: Blend::Add,
        state: wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        },
        fragment: "fs_brightness",
    },
    CaptureBlend {
        blend: Blend::Darken,
        state: opaque_target(wgpu::BlendFactor::One, wgpu::BlendFactor::One, wgpu::BlendOperation::Min),
        fragment: "fs_darken",
    },
    CaptureBlend {
        blend: Blend::Multiply,
        state: opaque_target(wgpu::BlendFactor::Dst, wgpu::BlendFactor::OneMinusSrcAlpha, wgpu::BlendOperation::Add),
        fragment: "fs_main",
    },
];

#[derive(Debug, Clone)]
pub struct CaptureScene {
    pub quads: Range<usize>,
    pub origin: [f32; 2],
    pub background: Option<u32>,
}

pub struct CaptureSurface {
    region: Region,
    drawn: Vec<Instance>,
    key: Option<(Option<u32>, u64)>,
}

impl CaptureSurface {
    pub fn rect(&self) -> TexRect {
        self.region.rect
    }
}

struct Target {
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub(crate) struct CapturePass {
    pipelines: [wgpu::RenderPipeline; BLENDS.len()],
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: u64,
    staging: Vec<Instance>,
    batches: Vec<(Blend, Range<u32>)>,
    target: Option<Target>,
}

impl CapturePass {
    pub(crate) fn new(
        device: &wgpu::Device,
        pipelines: [wgpu::RenderPipeline; BLENDS.len()],
        globals_layout: &wgpu::BindGroupLayout,
        filters: &wgpu::Buffer,
    ) -> Self {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("capture globals"),
            layout: globals_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: filters.as_entire_binding() },
            ],
        });
        Self {
            pipelines,
            globals,
            globals_bg,
            instances: Renderer::instance_buffer(device, FIRST_INSTANCES),
            capacity: FIRST_INSTANCES,
            staging: Vec::new(),
            batches: Vec::new(),
            target: None,
        }
    }

    fn stage(&mut self, list: &DrawList, scene: &CaptureScene, (width, height): (u32, u32), filters: &FilterTable, atlas: &crate::Atlas) {
        let [left, top] = scene.origin;
        let (right, bottom) = (left + width as f32, top + height as f32);
        self.staging.clear();
        self.batches.clear();
        for q in list.quads.get(scene.quads.clone()).unwrap_or_default() {
            let reach = |axis: usize| {
                let (a, b) = (q.axis_x[axis], q.axis_y[axis]);
                (q.origin[axis] + a.min(0.0) + b.min(0.0), q.origin[axis] + a.max(0.0) + b.max(0.0))
            };
            let ((x0, x1), (y0, y1)) = (reach(0), reach(1));
            if x1 <= left || x0 >= right || y1 <= top || y0 >= bottom || !atlas.contains(q.tex.page) {
                continue;
            }
            let index = self.staging.len() as u32;
            self.staging.push(Instance::of(q, atlas.page_size, filters.index(q.filter)));
            match self.batches.last_mut() {
                Some((blend, range)) if *blend == q.blend => range.end = index + 1,
                _ => self.batches.push((q.blend, index..index + 1)),
            }
        }
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, origin: [f32; 2], size: (u32, u32)) {
        let needed = self.staging.len() as u64;
        if needed > self.capacity {
            self.capacity = needed.next_power_of_two();
            self.instances = Renderer::instance_buffer(device, self.capacity);
        }
        if needed > 0 {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        let globals = Globals { scale: [2.0 / size.0 as f32, 2.0 / size.1 as f32], offset: [-origin[0], -origin[1]] };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("capture target"),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            self.target = Some(Target { size, texture, view });
        }
    }

    fn draw(&self, encoder: &mut wgpu::CommandEncoder, atlas: &crate::Atlas, target: &Target, background: Option<u32>) {
        let clear = background.map_or(wgpu::Color::TRANSPARENT, |rgb| {
            let channel = |shift: u32| f64::from((rgb >> shift) & 0xFF) / 255.0;
            wgpu::Color { r: channel(16), g: channel(8), b: channel(0), a: 1.0 }
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("capture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.batches.is_empty() {
            return;
        }
        pass.set_bind_group(0, &self.globals_bg, &[]);
        pass.set_bind_group(1, atlas.bind_group(), &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        for (blend, range) in &self.batches {
            let index = BLENDS.iter().position(|b| b.blend == *blend).unwrap_or_default();
            pass.set_pipeline(&self.pipelines[index]);
            pass.draw(0..6, range.clone());
        }
    }
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

impl Renderer {
    pub fn capture_surface(&mut self, width: u32, height: u32) -> Option<CaptureSurface> {
        let region = self.atlas.allocate(&self.device, &self.queue, width, height)?;
        Some(CaptureSurface { region, drawn: Vec::new(), key: None })
    }

    pub fn free_capture(&mut self, surface: CaptureSurface) {
        self.free(surface.region);
    }

    fn stage_capture(&mut self, list: &DrawList, scene: &CaptureScene, size: (u32, u32)) {
        self.filter_table.sync(list.filters());
        if let Some(bytes) = self.filter_table.changes() {
            self.queue.write_buffer(&self.filters, 0, bytes);
            self.shown = None;
            self.canvas.holds = None;
        }
        self.capture.stage(list, scene, size, &self.filter_table, &self.atlas);
    }

    pub fn capture(&mut self, surface: &mut CaptureSurface, list: &DrawList, scene: &CaptureScene) {
        let rect = surface.rect();
        let size = (u32::from(rect.w), u32::from(rect.h));
        self.stage_capture(list, scene, size);
        let key = Some((scene.background, self.atlas.generation()));
        if surface.key == key && bytemuck::cast_slice::<Instance, u8>(&surface.drawn) == bytemuck::cast_slice(&self.capture.staging) {
            return;
        }
        surface.key = key;
        surface.drawn.clone_from(&self.capture.staging);
        self.capture.upload(&self.device, &self.queue, scene.origin, size);
        let Some(target) = &self.capture.target else { return };
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture") });
        self.capture.draw(&mut encoder, &self.atlas, target, scene.background);
        let destination = wgpu::TexelCopyTextureInfo {
            texture: self.atlas.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d { x: u32::from(rect.x), y: u32::from(rect.y), z: u32::from(rect.page) },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.copy_texture_to_texture(target.texture.as_image_copy(), destination, extent(size));
        self.queue.submit([encoder.finish()]);
        self.atlas.writes.note(rect);
        self.shown = None;
    }

    pub fn capture_pixels(&mut self, list: &DrawList, scene: &CaptureScene, size: (u32, u32)) -> Option<Readback> {
        let limits = self.device.limits();
        let row = size.0.checked_mul(PIXEL_BYTES)?.checked_next_multiple_of(ROW_ALIGNMENT)?;
        let side = limits.max_texture_dimension_2d;
        if size.0 > side || size.1 > side || u64::from(row) * u64::from(size.1) > limits.max_buffer_size {
            return None;
        }
        self.stage_capture(list, scene, size);
        self.capture.upload(&self.device, &self.queue, scene.origin, size);
        let target = &self.capture.target.take()?;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: u64::from(row) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture readback") });
        self.capture.draw(&mut encoder, &self.atlas, target, scene.background);
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size.1) };
        encoder.copy_texture_to_buffer(target.texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, extent(size));
        self.queue.submit([encoder.finish()]);
        let (sender, mapped) = channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        Some(Readback { buffer, mapped, row: row as usize, line: (size.0 * PIXEL_BYTES) as usize })
    }

    pub fn read_back(&self, readback: &Readback) -> Pixels {
        if self.is_lost() {
            return Pixels::Lost("the graphics device is lost".into());
        }
        let polled = self.device.poll(READING);
        if let Err(e) = polled {
            return Pixels::Lost(e.to_string());
        }
        match readback.mapped.try_recv() {
            Err(TryRecvError::Empty) => return Pixels::Waiting,
            Err(TryRecvError::Disconnected) => return Pixels::Lost("the device dropped the readback".into()),
            Ok(Err(e)) => return Pixels::Lost(e.to_string()),
            Ok(Ok(())) => {}
        }
        match readback.buffer.get_mapped_range(..) {
            Ok(data) => Pixels::Ready(data.chunks_exact(readback.row).flat_map(|line| &line[..readback.line]).copied().collect()),
            Err(e) => Pixels::Lost(e.to_string()),
        }
    }
}

const PATIENCE: Duration = Duration::from_secs(5);
const READING: wgpu::PollType = if cfg!(target_family = "wasm") {
    wgpu::PollType::Poll
} else {
    wgpu::PollType::Wait { submission_index: None, timeout: Some(PATIENCE) }
};

pub struct Readback {
    buffer: wgpu::Buffer,
    mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
    row: usize,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pixels {
    Waiting,
    Ready(Vec<u8>),
    Lost(String),
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{Quad, headless};

    fn scene(quads: Range<usize>, origin: [f32; 2]) -> CaptureScene {
        CaptureScene { quads, origin, background: Some(0x10_20_30) }
    }

    fn developed(renderer: &Renderer, readback: &Readback) -> Vec<u8> {
        let begun = Instant::now();
        while begun.elapsed() < PATIENCE {
            match renderer.read_back(readback) {
                Pixels::Waiting => std::thread::yield_now(),
                Pixels::Ready(pixels) => return pixels,
                Pixels::Lost(reason) => panic!("the capture was lost: {reason}"),
            }
        }
        panic!("the capture was not read back in {PATIENCE:?}");
    }

    #[test]
    fn captured_pixels_are_the_scene_behind_the_view() {
        let Some(mut renderer) = headless() else { return };
        let mut list = DrawList::default();
        let white = renderer.white();
        list.push(Quad::sprite(white, 0.0, 0.0, false).scaled(100.0, 100.0));
        list.push(Quad::sprite(white, 5.0, 5.0, false).tint(0xFF_00_00, 255));
        let readback = renderer.capture_pixels(&list, &scene(1..2, [4.0, 5.0]), (3, 2)).expect("capture target");
        let pixels = developed(&renderer, &readback);
        let at = |x: usize, y: usize| &pixels[(y * 3 + x) * 4..(y * 3 + x) * 4 + 4];
        assert_eq!(at(1, 0), &[255, 0, 0, 255]);
        assert_eq!(at(0, 0), &[0x10, 0x20, 0x30, 255]);
        assert_eq!(pixels.len(), 3 * 2 * 4);
    }

    #[test]
    fn a_scene_without_background_keeps_its_transparency_and_lights_their_brightness() {
        let Some(mut renderer) = headless() else { return };
        let mut list = DrawList::default();
        let white = renderer.white();
        list.push(Quad::sprite(white, 0.0, 0.0, false).tint(0xFF_FF_FF, 128));
        list.push(Quad::sprite(white, 1.0, 0.0, false).tint(0x80_00_00, 255).blend(Blend::Add));
        let see_through = CaptureScene { background: None, ..scene(0..2, [0.0, 0.0]) };
        let readback = renderer.capture_pixels(&list, &see_through, (3, 1)).expect("capture target");
        let pixels = developed(&renderer, &readback);
        assert_eq!(pixels, [128, 128, 128, 128, 128, 0, 0, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn a_picture_larger_than_the_graphics_card_takes_is_refused() {
        let Some(mut renderer) = headless() else { return };
        let list = DrawList::default();
        assert!(renderer.capture_pixels(&list, &scene(0..0, [0.0, 0.0]), (1 << 20, 1)).is_none());
        assert!(renderer.capture_pixels(&list, &scene(0..0, [0.0, 0.0]), (u32::MAX, 1)).is_none());
    }

    #[test]
    fn a_captured_surface_can_be_drawn_in_the_same_frame() {
        let Some(mut renderer) = headless() else { return };
        let mut surface = renderer.capture_surface(2, 2).expect("atlas room");
        let mut list = DrawList::default();
        list.push(Quad::sprite(renderer.white(), 10.0, 10.0, false).scaled(2.0, 2.0).tint(0x00_FF_00, 255));
        list.push(Quad::sprite(surface.rect(), 0.0, 0.0, false));
        renderer.capture(&mut surface, &list, &scene(0..1, [10.0, 10.0]));
        let pixels = renderer.render_to_rgba((4, 4), 1, &list);
        assert_eq!(&pixels[..4], &[0, 255, 0, 255]);
        renderer.free_capture(surface);
    }
}
