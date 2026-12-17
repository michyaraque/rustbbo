#![forbid(unsafe_code)]

pub mod atlas;

use atlas::Atlas;
pub use atlas::{Region, TexRect};
use bytemuck::{Pod, Zeroable};

pub use atlas::premultiply;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Blend {
    #[default]
    Normal,
    Add,
    Darken,
    Multiply,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Instance {
    origin: [f32; 2],
    axis_x: [f32; 2],
    axis_y: [f32; 2],
    uv_rect: [f32; 4],
    uv_repeat: [f32; 2],
    color: [u8; 4],
    uv_offset: [f32; 2],
    add: [u8; 4],
    clip: [f32; 4],
}

#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub origin: [f32; 2],
    pub axis_x: [f32; 2],
    pub axis_y: [f32; 2],
    pub tex: TexRect,
    pub repeat: [f32; 2],
    pub offset: [f32; 2],
    pub color: [u8; 4],
    pub add: [u8; 3],
    pub clip: Clip,
    pub greyscale: bool,
    pub blend: Blend,
}

const GREYSCALE: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Clip {
    #[default]
    None,
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
}

impl Clip {
    fn encode(self) -> ([f32; 4], u8) {
        match self {
            Clip::None => ([0.0; 4], 0),
            Clip::Rect { x, y, w, h } => ([x, y, x + w, y + h], 1),
            Clip::Circle { cx, cy, r } => ([cx, cy, r, 0.0], 2),
        }
    }
}

impl Quad {
    pub fn sprite(tex: TexRect, x: f32, y: f32, flip: bool) -> Self {
        Self {
            origin: [x, y],
            axis_x: [tex.w as f32, 0.0],
            axis_y: [0.0, tex.h as f32],
            tex,
            repeat: [if flip { -1.0 } else { 1.0 }, 1.0],
            offset: [0.0, 0.0],
            color: [255; 4],
            add: [0; 3],
            clip: Clip::None,
            greyscale: false,
            blend: Blend::Normal,
        }
    }

    pub fn scaled(mut self, w: f32, h: f32) -> Self {
        self.axis_x = [w, 0.0];
        self.axis_y = [0.0, h];
        self
    }

    pub fn tint(mut self, rgb: u32, alpha: u8) -> Self {
        self.color = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha];
        self
    }

    pub fn brighten(mut self, rgb: u32) -> Self {
        self.add = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
        self
    }

    pub fn translated(mut self, dx: f32, dy: f32) -> Self {
        self.origin = [self.origin[0] + dx, self.origin[1] + dy];
        self.clip = match self.clip {
            Clip::None => Clip::None,
            Clip::Rect { x, y, w, h } => Clip::Rect { x: x + dx, y: y + dy, w, h },
            Clip::Circle { cx, cy, r } => Clip::Circle { cx: cx + dx, cy: cy + dy, r },
        };
        self
    }

    pub fn greyscale(mut self) -> Self {
        self.greyscale = true;
        self
    }

    pub fn clip(mut self, clip: Clip) -> Self {
        self.clip = clip;
        self
    }

    pub fn blend(mut self, blend: Blend) -> Self {
        self.blend = blend;
        self
    }
}

#[derive(Default)]
pub struct DrawList {
    pub quads: Vec<Quad>,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.quads.clear();
    }
    pub fn push(&mut self, q: Quad) {
        self.quads.push(q);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    scale: [f32; 2],
    offset: [f32; 2],
}

struct Batch {
    page: u16,
    blend: Blend,
    range: std::ops::Range<u32>,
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
    globals_bg: wgpu::BindGroup,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    staging: Vec<Instance>,
    batches: Vec<Batch>,
    white: TexRect,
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
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let page_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atlas page"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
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
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Float32x2, 5 => Unorm8x4, 6 => Float32x2, 7 => Unorm8x4, 8 => Float32x4
        ];
        let make = |label: &str, blend: wgpu::BlendState, fragment: &str| {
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
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let instance_capacity = 4096;
        let instances = Self::instance_buffer(&device, instance_capacity);
        let mut atlas = Atlas::new(&device, page_layout);
        let white = atlas.insert(&device, &queue, 1, 1, &[255, 255, 255, 255]).unwrap().rect;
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
            globals_bg,
            instances,
            instance_capacity,
            staging: Vec::new(),
            batches: Vec::new(),
            white,
            clear_color: wgpu::Color::BLACK,
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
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
        }
        .tint(rgb, alpha)
    }

    pub fn upload(&mut self, w: u32, h: u32, premultiplied_rgba: &[u8]) -> Option<Region> {
        self.atlas.insert(&self.device, &self.queue, w, h, premultiplied_rgba)
    }

    pub fn free(&mut self, region: Region) {
        self.atlas.remove(region);
    }

    pub fn render(&mut self, target: &wgpu::TextureView, size: (u32, u32), zoom: u32, list: &DrawList) {
        let page_size = self.atlas.page_size;
        self.staging.clear();
        self.batches.clear();
        for q in &list.quads {
            if self.atlas.bind_group(q.tex.page).is_none() {
                continue;
            }
            let i = self.staging.len() as u32;
            let (clip, clip_mode) = q.clip.encode();
            self.staging.push(Instance {
                origin: q.origin,
                axis_x: q.axis_x,
                axis_y: q.axis_y,
                uv_rect: q.tex.uv_rect(page_size),
                uv_repeat: q.repeat,
                color: q.color,
                uv_offset: q.offset,
                add: [q.add[0], q.add[1], q.add[2], clip_mode | if q.greyscale { GREYSCALE } else { 0 }],
                clip,
            });
            match self.batches.last_mut() {
                Some(b) if b.page == q.tex.page && b.blend == q.blend => b.range.end = i + 1,
                _ => self.batches.push(Batch { page: q.tex.page, blend: q.blend, range: i..i + 1 }),
            }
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

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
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
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if needed > 0 {
                pass.set_bind_group(0, &self.globals_bg, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                for b in &self.batches {
                    pass.set_pipeline(match b.blend {
                        Blend::Normal => &self.normal,
                        Blend::Add => &self.add,
                        Blend::Darken => &self.darken,
                        Blend::Multiply => &self.multiply,
                    });
                    pass.set_bind_group(1, self.atlas.bind_group(b.page).unwrap(), &[]);
                    pass.draw(0..6, b.range.clone());
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        if self.staging.capacity() > 65536 && self.staging.len() < 4096 {
            self.staging = Vec::new();
        }
    }

    pub fn last_draw_calls(&self) -> usize {
        self.batches.len()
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

pub fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mut f = std::pin::pin!(f);
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}
