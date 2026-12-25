use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};

use crate::lamps::Lamp;
use crate::lighting::{Grade, Lighting, Surface};
use crate::relief::Relief;
use crate::quad::{Blend, Clip, Quad};
use crate::silhouettes::Caster;

const SHRINK: u32 = 4;
const BLUR_QUALITY: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spotlight {
    pub center: [f32; 2],
    pub radii: [f32; 2],
    pub inner: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Darkness {
    pub opacity: f32,
    pub light: Option<Spotlight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SceneFilter {
    pub blur: f32,
    pub darkness: Option<Darkness>,
    pub lighting: Option<Lighting>,
    pub grade: Option<Grade>,
}

impl SceneFilter {
    pub fn is_active(&self) -> bool {
        self.blur > 0.0 || self.darkness.is_some() || self.repaints()
    }

    pub(crate) fn repaints(&self) -> bool {
        self.lighting.is_some() || self.grade.is_some()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub quads: Range<usize>,
    pub filter: SceneFilter,
    pub lights: Vec<u8>,
    pub surfaces: Vec<Surface>,
    pub lamps: Vec<Lamp>,
    pub casters: Vec<Caster>,
    pub casts: Vec<u8>,
    pub relief: Option<Arc<Relief>>,
}

impl Scene {
    pub(crate) fn clear(&mut self) {
        self.quads = 0..0;
        self.filter = SceneFilter::default();
        self.lights.clear();
        self.surfaces.clear();
        self.lamps.clear();
        self.casters.clear();
        self.casts.clear();
        self.relief = None;
    }

    pub(crate) fn lit<'a>(&'a self, quads: &'a [Quad]) -> impl Iterator<Item = Quad> + 'a {
        let room = quads.get(self.quads.clone()).unwrap_or_default();
        let shown = room.iter().zip(&self.lights).filter(|(q, _)| q.blend != Blend::Add);
        shown.skip_while(|(_, light)| **light == 0).map(|(q, &light)| Quad {
            color: [0, 0, 0, q.color[3]],
            add: [light; 3],
            greyscale: false,
            filter: None,
            blend: Blend::Normal,
            ..*q
        })
    }
}

pub(crate) fn scaled_about(mut q: Quad, pivot: [f32; 2], scale: f32) -> Quad {
    let at = |x: f32, y: f32| [pivot[0] + (x - pivot[0]) * scale, pivot[1] + (y - pivot[1]) * scale];
    q.origin = at(q.origin[0], q.origin[1]);
    q.axis_x = q.axis_x.map(|v| v * scale);
    q.axis_y = q.axis_y.map(|v| v * scale);
    q.clip = match q.clip {
        Clip::None => Clip::None,
        Clip::Rect { x, y, w, h } => {
            let [x, y] = at(x, y);
            Clip::Rect { x, y, w: w * scale, h: h * scale }
        }
        Clip::Circle { cx, cy, r } => {
            let [cx, cy] = at(cx, cy);
            Clip::Circle { cx, cy, r: r * scale }
        }
    };
    q
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassData {
    a: [f32; 4],
    b: [f32; 4],
}

struct Uniforms {
    shrink: wgpu::Buffer,
    across: wgpu::Buffer,
    down: wgpu::Buffer,
    mix: wgpu::Buffer,
    darkness: wgpu::Buffer,
}

struct BlurTargets {
    size: (u32, u32),
    zoom: u32,
    room: wgpu::TextureView,
    small: [wgpu::TextureView; 2],
    shrink: wgpu::BindGroup,
    across: wgpu::BindGroup,
    down: wgpu::BindGroup,
    mix: wgpu::BindGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mask {
    Used,
    Unused,
}

struct LightMask {
    size: (u32, u32),
    view: wgpu::TextureView,
    darkness: wgpu::BindGroup,
}

pub(crate) struct ScenePass {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    shrink: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    mix: wgpu::RenderPipeline,
    darkness: wgpu::RenderPipeline,
    uniforms: Uniforms,
    unlit: wgpu::BindGroup,
    blur_targets: Option<BlurTargets>,
    mask: Option<LightMask>,
    passes: usize,
}

fn edge_weight(size: f32) -> f32 {
    let radius = (size - 1.0) / 2.0;
    let inner = radius.ceil() - 1.0;
    ((radius - inner) * 255.0).floor() / 255.0
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat, (width, height): (u32, u32)) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene target"),
        size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl ScenePass {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let image = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene pass"),
            entries: &[
                entry(0, uniform),
                entry(1, image),
                entry(2, image),
                entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, fragment: &str, blend: Option<wgpu::BlendState>| {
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
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let buffer = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<PassData>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = Uniforms {
            shrink: buffer("scene shrink"),
            across: buffer("scene blur across"),
            down: buffer("scene blur down"),
            mix: buffer("scene mix"),
            darkness: buffer("scene darkness"),
        };
        let black = texture(device, format, (1, 1));
        let unlit = Self::bind(device, &layout, &sampler, &uniforms.darkness, &black, &black);
        Self {
            shrink: pipeline("scene shrink", "fs_shrink", None),
            blur: pipeline("scene blur", "fs_blur", None),
            mix: pipeline("scene mix", "fs_mix", None),
            darkness: pipeline("scene darkness", "fs_darkness", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            layout,
            sampler,
            format,
            uniforms,
            unlit,
            blur_targets: None,
            mask: None,
            passes: 0,
        }
    }

    fn bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        uniform: &wgpu::Buffer,
        source: &wgpu::TextureView,
        aux: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene pass"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(source) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(aux) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }

    pub(crate) fn release(&mut self) {
        self.blur_targets = None;
        self.mask = None;
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        zoom: u32,
        filter: &SceneFilter,
        mask: Mask,
    ) {
        let zoom = zoom.max(1);
        if filter.blur > 0.0 {
            self.prepare_blur(device, queue, size, zoom, filter.blur);
        } else {
            self.blur_targets = None;
        }
        if let Some(darkness) = &filter.darkness {
            self.prepare_darkness(queue, zoom as f32, darkness);
        }
        if mask == Mask::Unused {
            self.mask = None;
        } else if self.mask.as_ref().is_none_or(|m| m.size != size) {
            let view = texture(device, self.format, size);
            let darkness = Self::bind(device, &self.layout, &self.sampler, &self.uniforms.darkness, &view, &view);
            self.mask = Some(LightMask { size, view, darkness });
        }
    }

    fn prepare_blur(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), zoom: u32, blur: f32) {
        let factor = SHRINK * zoom;
        if self.blur_targets.as_ref().is_none_or(|t| t.size != size || t.zoom != zoom) {
            let small = || texture(device, self.format, (size.0.div_ceil(factor), size.1.div_ceil(factor)));
            let (room, small) = (texture(device, self.format, size), [small(), small()]);
            let bind = |uniform: &wgpu::Buffer, source: &wgpu::TextureView, aux: &wgpu::TextureView| {
                Self::bind(device, &self.layout, &self.sampler, uniform, source, aux)
            };
            self.blur_targets = Some(BlurTargets {
                size,
                zoom,
                shrink: bind(&self.uniforms.shrink, &room, &room),
                across: bind(&self.uniforms.across, &small[0], &small[0]),
                down: bind(&self.uniforms.down, &small[1], &small[1]),
                mix: bind(&self.uniforms.mix, &room, &small[0]),
                room,
                small,
            });
        }
        let width = blur / SHRINK as f32;
        self.passes = if width > 1.0 { BLUR_QUALITY } else { 0 };
        let write = |buffer: &wgpu::Buffer, a: [f32; 4]| queue.write_buffer(buffer, 0, bytemuck::bytes_of(&PassData { a, b: [0.0; 4] }));
        write(&self.uniforms.shrink, [factor as f32, 0.0, 0.0, 0.0]);
        write(&self.uniforms.across, [1.0, 0.0, width, edge_weight(width)]);
        write(&self.uniforms.down, [0.0, 1.0, width, edge_weight(width)]);
        write(&self.uniforms.mix, [factor as f32, width.min(1.0), 0.0, 0.0]);
    }

    fn prepare_darkness(&self, queue: &wgpu::Queue, zoom: f32, darkness: &Darkness) {
        let (center, radii, inner) = darkness.light.map_or(([0.0; 2], [0.0; 2], 0.0), |l| (l.center, l.radii, l.inner));
        let data = PassData {
            a: [center[0] * zoom, center[1] * zoom, radii[0] * zoom, radii[1] * zoom],
            b: [inner.round(), darkness.opacity.clamp(0.0, 1.0), 0.0, 0.0],
        };
        queue.write_buffer(&self.uniforms.darkness, 0, bytemuck::bytes_of(&data));
    }

    pub(crate) fn room_target(&self) -> Option<&wgpu::TextureView> {
        self.blur_targets.as_ref().map(|t| &t.room)
    }

    pub(crate) fn mask_target(&self) -> Option<&wgpu::TextureView> {
        self.mask.as_ref().map(|m| &m.view)
    }

    pub(crate) fn blur(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(t) = &self.blur_targets else { return };
        let mut run = |target: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene blur"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        run(&t.small[0], &self.shrink, &t.shrink);
        for _ in 0..self.passes {
            run(&t.small[1], &self.blur, &t.across);
            run(&t.small[0], &self.blur, &t.down);
        }
    }

    fn full(pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub(crate) fn composite(&self, pass: &mut wgpu::RenderPass, filter: &SceneFilter) {
        if let Some(t) = &self.blur_targets {
            Self::full(pass, &self.mix, &t.mix);
        }
        if filter.darkness.is_some() {
            Self::full(pass, &self.darkness, self.mask.as_ref().map_or(&self.unlit, |m| &m.darkness));
        }
    }
}
