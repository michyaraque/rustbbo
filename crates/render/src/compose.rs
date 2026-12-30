use bytemuck::{Pod, Zeroable};

use crate::atlas::{Atlas, Region};
use crate::quad::{Blend, Quad};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OuterGlow {
    pub color: u32,
    pub alpha: f64,
    pub blur_x: f64,
    pub blur_y: f64,
    pub strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowFilter {
    pub color: u32,
    pub alpha: f64,
    pub blur_x: f64,
    pub blur_y: f64,
    pub strength: f64,
    pub quality: u32,
    pub inner: bool,
    pub knockout: bool,
}

fn edge_weight(size: f64) -> f64 {
    let radius = (size - 1.0) / 2.0;
    let inner = radius.ceil() - 1.0;
    ((radius - inner) * 255.0).floor() / 255.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarVolume {
    #[default]
    Off,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ComposeKind {
    Image,
    Half,
    Glow { first: OuterGlow, second: Option<OuterGlow> },
    Filters([Option<GlowFilter>; 2]),
    Masked { masks: u32 },
}

pub struct Composite<'a> {
    pub width: u32,
    pub height: u32,
    pub quads: &'a [Quad],
    pub kind: ComposeKind,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassData {
    blur: [f32; 4],
    size: [f32; 4],
    color: [f32; 4],
    glow: [f32; 4],
}

const SLOTS: usize = 7;
const SIZE_SLOT: usize = 6;
const SOURCE: usize = 0;
const FIRST: usize = 1;
const SECOND: usize = 2;
const OUTPUT: usize = 3;
const MAX_QUALITY: u32 = 15;

struct Targets {
    size: (u32, u32),
    textures: Vec<wgpu::Texture>,
    views: Vec<wgpu::TextureView>,
    groups: [[Option<wgpu::BindGroup>; 4]; 4],
}

pub(crate) struct Pipelines {
    pub image: wgpu::RenderPipeline,
    pub darken: wgpu::RenderPipeline,
    pub silhouette: wgpu::RenderPipeline,
}

pub(crate) struct Compositor {
    pipelines: Pipelines,
    blur: wgpu::RenderPipeline,
    glow_first: wgpu::RenderPipeline,
    glow_over: wgpu::RenderPipeline,
    half: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    volume: wgpu::RenderPipeline,
    pub(crate) avatar_volume: AvatarVolume,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    stride: u64,
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: u64,
    staging: Vec<crate::Instance>,
    darkening: Vec<bool>,
    targets: Option<Targets>,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn channel(color: u32, shift: u32) -> f32 {
    ((color >> shift) & 255) as f32 / 255.0
}

fn blur_data(size: f64, horizontal: bool, extent: [f32; 4]) -> PassData {
    let dir = if horizontal { [1.0, 0.0] } else { [0.0, 1.0] };
    PassData { blur: [dir[0], dir[1], size as f32, edge_weight(size) as f32], size: extent, color: [0.0; 4], glow: [0.0; 4] }
}

fn glow_data(g: &OuterGlow, extent: [f32; 4]) -> PassData {
    filter_data(&GlowFilter { color: g.color, alpha: g.alpha, blur_x: g.blur_x, blur_y: g.blur_y, strength: g.strength, quality: 1, inner: false, knockout: true }, extent)
}

fn filter_data(g: &GlowFilter, extent: [f32; 4]) -> PassData {
    let flag = |on: bool| if on { 1.0 } else { 0.0 };
    PassData {
        blur: [0.0; 4],
        size: extent,
        color: [channel(g.color, 16), channel(g.color, 8), channel(g.color, 0), g.alpha.clamp(0.0, 1.0) as f32],
        glow: [g.strength.clamp(0.0, 255.0) as f32, flag(g.inner), flag(g.knockout), 1.0],
    }
}

impl Compositor {
    pub(crate) fn new(device: &wgpu::Device, pipelines: Pipelines, globals_layout: &wgpu::BindGroupLayout, filters: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("compose shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compose.wgsl").into()),
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("compose pass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<PassData>() as u64),
                    },
                    count: None,
                },
                texture(1),
                texture(2),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("compose layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |label: &str, entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let blur = make("compose blur", "fs_blur", None);
        let glow_first = make("compose glow", "fs_glow", None);
        let glow_over = make("compose glow over", "fs_glow", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        let half = make("compose half", "fs_half", None);
        let mask = make("compose mask", "fs_mask", None);
        let volume = make("compose volume", "fs_volume", None);
        let align = device.limits().min_uniform_buffer_offset_alignment as u64;
        let stride = (std::mem::size_of::<PassData>() as u64).div_ceil(align) * align;
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("compose passes"),
            size: stride * SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("compose globals"),
            size: std::mem::size_of::<crate::Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("compose globals"),
            layout: globals_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: filters.as_entire_binding() },
            ],
        });
        let capacity = 64;
        Self {
            pipelines,
            blur,
            glow_first,
            glow_over,
            half,
            mask,
            volume,
            avatar_volume: AvatarVolume::default(),
            layout,
            uniforms,
            stride,
            globals,
            globals_bg,
            instances: crate::Renderer::instance_buffer(device, capacity),
            capacity,
            staging: Vec::new(),
            darkening: Vec::new(),
            targets: None,
        }
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size.0 >= w && t.size.1 >= h) {
            return;
        }
        let old = self.targets.as_ref().map_or((0, 0), |t| t.size);
        let size = (w.max(old.0).next_power_of_two(), h.max(old.1).next_power_of_two());
        let textures: Vec<wgpu::Texture> = (0..4)
            .map(|_| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("compose target"),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            })
            .collect();
        let views = textures.iter().map(|t| t.create_view(&Default::default())).collect();
        self.targets = Some(Targets { size, textures, views, groups: Default::default() });
    }

    fn group(&mut self, device: &wgpu::Device, source: usize, aux: usize) -> wgpu::BindGroup {
        let targets = self.targets.as_mut().expect("compose targets");
        if let Some(g) = &targets.groups[source][aux] {
            return g.clone();
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("compose pass"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.uniforms,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<PassData>() as u64),
                    }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.views[source]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.views[aux]) },
            ],
        });
        targets.groups[source][aux] = Some(group.clone());
        group
    }

    fn view(&self, index: usize) -> &wgpu::TextureView {
        &self.targets.as_ref().expect("compose targets").views[index]
    }

    fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: bool, w: u32, h: u32) -> wgpu::RenderPass<'e> {
        let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("compose"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, w, h);
        pass
    }

    #[allow(clippy::too_many_arguments)]
    fn full_pass(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        slot: usize,
        (source, aux, target): (usize, usize, usize),
        clear: bool,
        (w, h): (u32, u32),
    ) {
        let group = self.group(device, source, aux);
        let view = self.view(target).clone();
        let mut pass = Self::pass(encoder, &view, clear, w, h);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[(slot as u64 * self.stride) as u32]);
        pass.draw(0..3, 0..1);
    }

    pub(crate) fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut Atlas,
        job: &Composite,
    ) -> Option<Region> {
        let (w, h) = (job.width.max(1), job.height.max(1));
        let halved = job.kind == ComposeKind::Half;
        let (sw, sh) = if halved { (w * 2, h * 2) } else { (w, h) };
        let region = atlas.allocate(device, queue, w, h)?;
        self.ensure_targets(device, sw, sh);
        self.staging.clear();
        self.darkening.clear();
        for q in job.quads {
            let Some(instance) = atlas.instance(q, 0) else { continue };
            self.staging.push(instance);
            self.darkening.push(q.blend == Blend::Darken);
        }
        let sprites = self.staging.len() as u32;
        let can_have_volume = matches!(job.kind, ComposeKind::Image | ComposeKind::Half | ComposeKind::Filters(_));
        let has_volume = self.avatar_volume == AvatarVolume::On && can_have_volume && job.quads.iter().any(|q| q.garment.is_shaped);
        if has_volume {
            for q in job.quads {
                let shaped = if q.garment.is_shaped { 0xFF00 } else { 0 };
                let label = q.tint(0, 255).brighten(u32::from(q.garment.order) << 16 | shaped);
                let Some(instance) = atlas.instance(&label, 0) else { continue };
                self.staging.push(instance);
                self.darkening.push(false);
            }
        }
        let needed = self.staging.len() as u64;
        if needed > self.capacity {
            self.capacity = needed.next_power_of_two();
            self.instances = crate::Renderer::instance_buffer(device, self.capacity);
        }
        if needed > 0 {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        let globals = crate::Globals { scale: [2.0 / sw as f32, 2.0 / sh as f32], offset: [0.0, 0.0] };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let extent = [w as f32, h as f32, 0.0, 0.0];
        let mut passes = [PassData::zeroed(); SLOTS];
        let glows = match job.kind {
            ComposeKind::Image | ComposeKind::Half | ComposeKind::Filters(_) | ComposeKind::Masked { .. } => [None, None],
            ComposeKind::Glow { first, second } => [Some(first), second],
        };
        let filters = match job.kind {
            ComposeKind::Filters(filters) => filters,
            _ => [None, None],
        };
        for (i, f) in filters.iter().enumerate() {
            if let Some(f) = f {
                passes[i * 3] = blur_data(f.blur_x.clamp(0.0, 255.0), true, extent);
                passes[i * 3 + 1] = blur_data(f.blur_y.clamp(0.0, 255.0), false, extent);
                passes[i * 3 + 2] = filter_data(f, extent);
            }
        }
        for (i, g) in glows.iter().enumerate() {
            if let Some(g) = g {
                passes[i * 3] = blur_data(g.blur_x.clamp(0.0, 255.0), true, extent);
                passes[i * 3 + 1] = blur_data(g.blur_y.clamp(0.0, 255.0), false, extent);
                passes[i * 3 + 2] = glow_data(g, extent);
            }
        }
        let masks = match job.kind {
            ComposeKind::Masked { masks } => masks.min(needed as u32),
            _ => 0,
        };
        let painted = sprites - masks;
        if halved || has_volume || masks > 0 {
            passes[SIZE_SLOT] = PassData { size: [sw as f32, sh as f32, 0.0, 0.0], ..PassData::zeroed() };
        }
        for (i, p) in passes.iter().enumerate().filter(|(_, p)| p.size[0] > 0.0) {
            queue.write_buffer(&self.uniforms, i as u64 * self.stride, bytemuck::bytes_of(p));
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("compose") });
        let layers = [(SOURCE, 0..painted), (FIRST, painted..needed as u32)];
        for (target, range) in layers.into_iter().take(if masks > 0 || has_volume { 2 } else { 1 }) {
            let view = self.view(target).clone();
            let mut pass = Self::pass(&mut encoder, &view, true, sw, sh);
            if !range.is_empty() {
                pass.set_bind_group(0, &self.globals_bg, &[]);
                pass.set_bind_group(1, atlas.bind_group(), &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                let mut first = range.start;
                for run in self.darkening[range.start as usize..range.end as usize].chunk_by(|a, b| a == b) {
                    pass.set_pipeline(match job.kind {
                        ComposeKind::Glow { .. } => &self.pipelines.silhouette,
                        _ if run[0] => &self.pipelines.darken,
                        _ => &self.pipelines.image,
                    });
                    let end = first + run.len() as u32;
                    pass.draw(0..6, first..end);
                    first = end;
                }
            }
        }
        let mut result = SOURCE;
        if has_volume {
            let volume = self.volume.clone();
            self.full_pass(device, &mut encoder, &volume, SIZE_SLOT, (SOURCE, FIRST, OUTPUT), true, (sw, sh));
            result = OUTPUT;
        }
        if halved {
            let half = self.half.clone();
            let target = if result == SOURCE { OUTPUT } else { SOURCE };
            self.full_pass(device, &mut encoder, &half, SIZE_SLOT, (result, result, target), true, (w, h));
            result = target;
        }
        if masks > 0 {
            let mask = self.mask.clone();
            self.full_pass(device, &mut encoder, &mask, SIZE_SLOT, (SOURCE, FIRST, OUTPUT), true, (w, h));
            result = OUTPUT;
        }
        for (i, g) in glows.iter().enumerate() {
            let Some(g) = g else { continue };
            let mut blurred = SOURCE;
            for (slot, size) in [(i * 3, g.blur_x), (i * 3 + 1, g.blur_y)] {
                if size.clamp(0.0, 255.0) > 1.0 {
                    let target = if blurred == FIRST { SECOND } else { FIRST };
                    let blur = self.blur.clone();
                    self.full_pass(device, &mut encoder, &blur, slot, (blurred, blurred, target), true, (w, h));
                    blurred = target;
                }
            }
            let pipeline = if i == 0 { self.glow_first.clone() } else { self.glow_over.clone() };
            self.full_pass(device, &mut encoder, &pipeline, i * 3 + 2, (SOURCE, blurred, OUTPUT), i == 0, (w, h));
            result = OUTPUT;
        }
        for (i, f) in filters.iter().enumerate() {
            let Some(f) = f else { continue };
            let mut blurred = result;
            for _ in 0..f.quality.min(MAX_QUALITY) {
                for (slot, size) in [(i * 3, f.blur_x), (i * 3 + 1, f.blur_y)] {
                    if size.clamp(0.0, 255.0) > 1.0 {
                        let target = if blurred == FIRST { SECOND } else { FIRST };
                        let blur = self.blur.clone();
                        self.full_pass(device, &mut encoder, &blur, slot, (blurred, blurred, target), true, (w, h));
                        blurred = target;
                    }
                }
            }
            let target = if result == SOURCE { OUTPUT } else { SOURCE };
            let pipeline = self.glow_first.clone();
            self.full_pass(device, &mut encoder, &pipeline, i * 3 + 2, (result, blurred, target), true, (w, h));
            result = target;
        }
        let targets = self.targets.as_ref().expect("compose targets");
        encoder.copy_texture_to_texture(
            targets.textures[result].as_image_copy(),
            atlas.place(region.rect)?,
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        Some(region)
    }
}
