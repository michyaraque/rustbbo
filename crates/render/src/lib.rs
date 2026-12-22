#![forbid(unsafe_code)]

pub mod atlas;
mod capture;
mod compose;
pub mod filter;
mod gpu_timer;
mod quad;
mod retained;
mod scene;
mod zoom_proxy;

use atlas::Atlas;
pub use atlas::{Region, TexRect};
use bytemuck::{Pod, Zeroable};

pub use atlas::premultiply;
pub use capture::{CaptureScene, CaptureSurface, Pixels, Readback};
use compose::Compositor;
pub use compose::{ComposeKind, Composite, GlowFilter, OuterGlow};
use filter::FilterTable;
pub use filter::{ColorMatrix, Filter, InnerGlow};
use quad::GREYSCALE;
pub use quad::{Blend, Clip, DrawList, FilterId, ZoomProxy, Quad, intern};
pub use retained::Retained;
use scene::ScenePass;
pub use scene::{Darkness, Scene, SceneFilter, Spotlight};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Instance {
    origin: [f32; 2],
    axis_x: [f32; 2],
    axis_y: [f32; 2],
    uv_rect: [f32; 4],
    uv_repeat: [f32; 2],
    color: [u8; 4],
    uv_offset: [f32; 2],
    add: [u8; 4],
    clip: [f32; 4],
    filter: u32,
    layer: u32,
    opacity: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Globals {
    pub(crate) scale: [f32; 2],
    pub(crate) offset: [f32; 2],
}

impl Instance {
    pub(crate) fn of(q: &Quad, page_size: u32, filter: u32) -> Self {
        let (clip, clip_mode) = q.clip.encode();
        Self {
            origin: q.origin,
            axis_x: q.axis_x,
            axis_y: q.axis_y,
            uv_rect: q.tex.uv_rect(page_size),
            uv_repeat: q.repeat,
            color: q.color,
            uv_offset: q.offset,
            add: [q.add[0], q.add[1], q.add[2], clip_mode | if q.greyscale { GREYSCALE } else { 0 }],
            clip,
            filter,
            layer: q.tex.page as u32,
            opacity: q.opacity,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Batch {
    blend: Blend,
    range: std::ops::Range<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SceneCut {
    at: usize,
    filter: SceneFilter,
    lit: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    size: (u32, u32),
    zoom: u32,
    proxy: Option<([f32; 2], f32)>,
    composite_at: Option<usize>,
    scene: Option<SceneCut>,
    atlas: u64,
    clear: wgpu::Color,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub atlas: Atlas,
    pub format: wgpu::TextureFormat,
    normal: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    darken: wgpu::RenderPipeline,
    multiply: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    filters: wgpu::Buffer,
    filter_table: FilterTable,
    globals_bg: wgpu::BindGroup,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    staging: Vec<Instance>,
    batches: Vec<Batch>,
    shown_staging: Vec<Instance>,
    shown_batches: Vec<Batch>,
    shown_proxy_batches: Vec<Batch>,
    shown: Option<Shown>,
    composite_at: Option<usize>,
    scene_cut: Option<SceneCut>,
    white: TexRect,
    timer: Option<gpu_timer::GpuTimer>,
    compositor: Compositor,
    capture: capture::CapturePass,
    proxy: zoom_proxy::ZoomProxyPass,
    scene: ScenePass,
    proxy_batches: Vec<Batch>,
    pub clear_color: wgpu::Color,
}

impl Renderer {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("quad shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let page_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atlas page"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("quad layout"),
            bind_group_layouts: &[Some(&globals_layout), Some(&page_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Float32x2, 5 => Unorm8x4, 6 => Float32x2, 7 => Unorm8x4, 8 => Float32x4, 9 => Uint32, 10 => Uint32, 11 => Float32
        ];
        let make_for = |label: &str, blend: wgpu::BlendState, fragment: &str, format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let make = |label: &str, blend: wgpu::BlendState, fragment: &str| make_for(label, blend, fragment, format);
        let compose_pipelines = compose::Pipelines {
            image: make_for("compose image", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, "fs_main", wgpu::TextureFormat::Rgba8Unorm),
            silhouette: make_for("compose silhouette", wgpu::BlendState::REPLACE, "fs_silhouette", wgpu::TextureFormat::Rgba8Unorm),
        };
        let capture_pipelines = capture::BLENDS.map(|b| make_for("capture", b.state, b.fragment, capture::FORMAT));
        let normal = make("quad normal", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, "fs_main");
        let darken = make(
            "quad darken",
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Min,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs_darken",
        );
        let add = make(
            "quad add",
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs_main",
        );
        let multiply = make(
            "quad multiply",
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Dst,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs_main",
        );
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let filter_table = FilterTable::default();
        let filters = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("filters"),
            size: filter_table.bytes().len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: filters.as_entire_binding() },
            ],
        });
        let compositor = Compositor::new(&device, compose_pipelines, &globals_layout, &filters);
        let capture = capture::CapturePass::new(&device, capture_pipelines, &globals_layout, &filters);
        let proxy = zoom_proxy::ZoomProxyPass::new(&device, format, &globals_layout, &filters);
        let scene = ScenePass::new(&device, format);
        let instance_capacity = 4096;
        let instances = Self::instance_buffer(&device, instance_capacity);
        let mut atlas = Atlas::new(&device, page_layout);
        let white = atlas.insert(&device, &queue, 1, 1, &[255, 255, 255, 255]).unwrap().rect;
        let timer = gpu_timer::GpuTimer::new(&device, &queue);
        Self {
            device,
            queue,
            atlas,
            format,
            normal,
            add,
            darken,
            multiply,
            globals,
            filters,
            filter_table,
            globals_bg,
            instances,
            instance_capacity,
            staging: Vec::new(),
            batches: Vec::new(),
            shown_staging: Vec::new(),
            shown_batches: Vec::new(),
            shown_proxy_batches: Vec::new(),
            shown: None,
            composite_at: None,
            scene_cut: None,
            timer,
            white,
            compositor,
            capture,
            proxy,
            scene,
            proxy_batches: Vec::new(),
            clear_color: wgpu::Color::BLACK,
        }
    }

    pub(crate) fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: capacity * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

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

    fn stage(&mut self, q: &Quad, page_size: u32, split: bool, proxied: bool) {
        let i = self.staging.len() as u32;
        self.staging.push(Instance::of(q, page_size, self.filter_table.index(q.filter)));
        let batches = if proxied { &mut self.proxy_batches } else { &mut self.batches };
        match batches.last_mut() {
            Some(b) if b.blend == q.blend && b.range.end == i && !split => b.range.end = i + 1,
            _ => batches.push(Batch { blend: q.blend, range: i..i + 1 }),
        }
    }

    fn pipeline(&self, blend: Blend) -> &wgpu::RenderPipeline {
        match blend {
            Blend::Normal => &self.normal,
            Blend::Add => &self.add,
            Blend::Darken => &self.darken,
            Blend::Multiply => &self.multiply,
        }
    }

    pub fn render(&mut self, target: &wgpu::TextureView, size: (u32, u32), zoom: u32, list: &DrawList) {
        self.prepare(size, zoom, list);
        self.draw(target);
    }

    pub fn invalidate(&mut self) {
        self.shown = None;
    }

    pub fn prepare(&mut self, size: (u32, u32), zoom: u32, list: &DrawList) -> bool {
        self.atlas.shrink(&self.device, &self.queue);
        let page_size = self.atlas.page_size;
        std::mem::swap(&mut self.staging, &mut self.shown_staging);
        std::mem::swap(&mut self.batches, &mut self.shown_batches);
        std::mem::swap(&mut self.proxy_batches, &mut self.shown_proxy_batches);
        self.staging.clear();
        self.batches.clear();
        self.proxy_batches.clear();
        self.filter_table.sync(list.filters());
        let proxy = list.proxy.as_ref().filter(|h| !h.quads.is_empty() && h.quads.end <= list.quads.len());
        if let Some(h) = proxy {
            for q in &list.quads[h.quads.clone()] {
                if self.atlas.contains(q.tex.page) {
                    self.stage(q, page_size, false, true);
                }
            }
        }
        let filtered = Some(&list.scene).filter(|s| s.filter.is_active() && s.quads.end <= list.quads.len());
        let (mut composite_at, mut scene_at) = (None, None);
        for (index, q) in list.quads.iter().enumerate() {
            if proxy.is_some_and(|h| h.quads.contains(&index)) {
                continue;
            }
            let mut split = false;
            if proxy.is_some_and(|h| index >= h.quads.end) && composite_at.is_none() {
                composite_at = Some(self.batches.len());
                split = true;
            }
            if filtered.is_some_and(|s| index >= s.quads.end) && scene_at.is_none() {
                scene_at = Some(self.batches.len());
                split = true;
            }
            if self.atlas.contains(q.tex.page) {
                self.stage(q, page_size, split, false);
            }
        }
        self.composite_at = proxy.map(|_| composite_at.unwrap_or(self.batches.len()));
        self.scene_cut = filtered.map(|scene| {
            let first = self.staging.len() as u32;
            for q in scene.lit(&list.quads).filter(|q| self.atlas.contains(q.tex.page)) {
                let q = proxy.map_or(q, |h| scene::scaled_about(q, h.pivot, h.scale));
                self.staging.push(Instance::of(&q, page_size, 0));
            }
            SceneCut { at: scene_at.unwrap_or(self.batches.len()), filter: scene.filter, lit: (first, self.staging.len() as u32) }
        });
        let shown = Shown {
            size,
            zoom,
            proxy: proxy.map(|h| (h.pivot, h.scale)),
            composite_at: self.composite_at,
            scene: self.scene_cut,
            atlas: self.atlas.generation(),
            clear: self.clear_color,
        };
        let filters = self.filter_table.changes();
        let same = filters.is_none()
            && self.shown == Some(shown)
            && self.batches == self.shown_batches
            && self.proxy_batches == self.shown_proxy_batches
            && bytemuck::cast_slice::<Instance, u8>(&self.staging) == bytemuck::cast_slice::<Instance, u8>(&self.shown_staging);
        if let Some(bytes) = filters {
            self.queue.write_buffer(&self.filters, 0, bytes);
        }
        self.shown = Some(shown);
        if same {
            return false;
        }
        let needed = self.staging.len() as u64;
        if needed > self.instance_capacity {
            self.instance_capacity = needed.next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
        }
        if needed > 0 {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let z = zoom.max(1) as f32;
        let g = Globals { scale: [2.0 * z / w, 2.0 * z / h], offset: [0.0, 0.0] };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        match proxy {
            Some(h) => self.proxy.prepare(&self.device, &self.queue, size, zoom, h.pivot, h.scale),
            None => self.proxy.release(),
        }
        match &self.scene_cut {
            Some(cut) => {
                let mask = if cut.lit.0 < cut.lit.1 { scene::Mask::Used } else { scene::Mask::Unused };
                self.scene.prepare(&self.device, &self.queue, size, zoom, &cut.filter, mask);
            }
            None => self.scene.release(),
        }
        true
    }

    pub fn draw(&mut self, target: &wgpu::TextureView) {
        let composite_at = self.composite_at;
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        if let (Some(_), Some(view)) = (composite_at, self.proxy.view()) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("zoom proxy scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if !self.proxy_batches.is_empty() {
                pass.set_bind_group(0, &self.proxy.globals_bg, &[]);
                pass.set_bind_group(1, self.atlas.bind_group(), &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                for b in &self.proxy_batches {
                    pass.set_pipeline(self.pipeline(b.blend));
                    pass.draw(0..6, b.range.clone());
                }
            }
        }
        if let Some(cut) = self.scene_cut {
            self.draw_scene(&mut encoder, cut);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("room"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(self.clear_color), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: self.timer.as_ref().and_then(|t| t.writes()),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let end = self.batches.len();
            match &self.scene_cut {
                None => self.draw_room(&mut pass, end),
                Some(cut) => {
                    if self.scene.room_target().is_none() {
                        self.draw_room(&mut pass, cut.at);
                    }
                    self.scene.composite(&mut pass, &cut.filter);
                    self.draw_batches(&mut pass, cut.at..end);
                }
            }
        }
        let timed = self.timer.as_ref().is_some_and(|t| t.writes().is_some());
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(timer) = &mut self.timer {
            timer.after_submit(&self.device, timed);
        }
        if self.staging.capacity() > 65536 && self.staging.len() < 4096 {
            self.staging.shrink_to(4096);
        }
    }

    fn begin_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: wgpu::Color) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    fn draw_scene(&self, encoder: &mut wgpu::CommandEncoder, cut: SceneCut) {
        if let Some(view) = self.scene.room_target() {
            self.draw_room(&mut Self::begin_pass(encoder, view, self.clear_color), cut.at);
            self.scene.blur(encoder);
        }
        if let Some(view) = self.scene.mask_target() {
            let mut pass = Self::begin_pass(encoder, view, wgpu::Color::BLACK);
            self.bind_quads(&mut pass);
            pass.set_pipeline(&self.normal);
            pass.draw(0..6, cut.lit.0..cut.lit.1);
        }
    }

    fn bind_quads(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.globals_bg, &[]);
        pass.set_bind_group(1, self.atlas.bind_group(), &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
    }

    fn draw_room(&self, pass: &mut wgpu::RenderPass, end: usize) {
        let Some(at) = self.composite_at.filter(|&at| at <= end) else { return self.draw_batches(pass, 0..end) };
        self.draw_batches(pass, 0..at);
        self.proxy.composite(pass);
        self.draw_batches(pass, at..end);
    }

    fn draw_batches(&self, pass: &mut wgpu::RenderPass, range: std::ops::Range<usize>) {
        if range.is_empty() {
            return;
        }
        self.bind_quads(pass);
        for batch in &self.batches[range] {
            pass.set_pipeline(self.pipeline(batch.blend));
            pass.draw(0..6, batch.range.clone());
        }
    }

    pub fn last_draw_calls(&self) -> usize {
        self.batches.len() + self.proxy_batches.len()
    }

    pub fn gpu_ms(&self) -> Option<f32> {
        self.timer.as_ref().and_then(|t| t.last_ms())
    }

    pub fn gpu_memory(&self) -> Option<u64> {
        self.device.generate_allocator_report().map(|r| r.total_reserved_bytes)
    }

    pub fn render_to_rgba(&mut self, size: (u32, u32), zoom: u32, list: &DrawList) -> Vec<u8> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        self.render(&view, size, zoom, list);
        let row = (size.0 * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * size.1) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size.1) },
            },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("mapped readback");
        let bgra = matches!(self.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        for y in 0..size.1 {
            let line = &data[(y * row) as usize..(y * row + size.0 * 4) as usize];
            for px in line.as_chunks::<4>().0 {
                if bgra {
                    out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                } else {
                    out.extend_from_slice(px);
                }
            }
        }
        out
    }
}

pub fn headless() -> Option<Renderer> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster_block(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = pollster_block(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    Some(Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm))
}

fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mut f = std::pin::pin!(f);
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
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
