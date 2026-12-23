const WHOLE: u32 = 100;
const LARGEST: u32 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Magnification {
    percent: u32,
}

impl Default for Magnification {
    fn default() -> Self {
        Self { percent: WHOLE }
    }
}

impl From<u32> for Magnification {
    fn from(times: u32) -> Self {
        Self::percent(times.saturating_mul(WHOLE))
    }
}

impl Magnification {
    pub const fn percent(percent: u32) -> Self {
        let percent = if percent < WHOLE { WHOLE } else { percent };
        Self { percent: if percent > LARGEST { LARGEST } else { percent } }
    }

    pub const fn in_percent(self) -> u32 {
        self.percent
    }

    pub fn factor(self) -> f32 {
        self.percent as f32 / WHOLE as f32
    }

    fn whole(self) -> Option<u32> {
        self.percent.is_multiple_of(WHOLE).then_some(self.percent / WHOLE)
    }

    pub fn shrink(self, (width, height): (u32, u32)) -> (u32, u32) {
        let side = |side: u32| match self.whole() {
            Some(times) => side / times,
            None => (u64::from(side) * u64::from(WHOLE)).div_ceil(u64::from(self.percent)) as u32,
        };
        (side(width), side(height))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wanted {
    size: (u32, u32),
    magnification: Magnification,
}

struct Picture {
    size: (u32, u32),
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

pub(crate) struct Stretch {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    factor: wgpu::Buffer,
    format: wgpu::TextureFormat,
    wanted: Option<Wanted>,
    picture: Option<Picture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Same,
    Other,
}

pub(crate) struct Fitted {
    pub(crate) size: (u32, u32),
    pub(crate) zoom: u32,
    pub(crate) change: Change,
}

impl Stretch {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stretch shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("stretch.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stretch"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stretch"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stretch"),
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_full"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_stretch"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let factor = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stretch factor"),
            size: std::mem::size_of::<[f32; 8]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { layout, pipeline, factor, format, wanted: None, picture: None }
    }

    pub(crate) fn fit(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), magnification: Magnification) -> Fitted {
        if let Some(zoom) = magnification.whole() {
            let change = if self.wanted.take().is_some() { Change::Other } else { Change::Same };
            self.picture = None;
            return Fitted { size, zoom, change };
        }
        let small = magnification.shrink((size.0.max(1), size.1.max(1)));
        let wanted = Wanted { size, magnification };
        let change = if self.wanted.replace(wanted) == Some(wanted) { Change::Same } else { Change::Other };
        if change == Change::Other {
            let factor = [magnification.factor(), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            queue.write_buffer(&self.factor, 0, bytemuck::bytes_of(&factor));
        }
        if self.picture.as_ref().is_none_or(|picture| picture.size != small) {
            self.picture = Some(self.picture_of(device, small));
        }
        Fitted { size: small, zoom: 1, change }
    }

    fn picture_of(&self, device: &wgpu::Device, size: (u32, u32)) -> Picture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stretch"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stretch"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: self.factor.as_entire_binding() },
            ],
        });
        Picture { size, view, bind_group }
    }

    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        self.picture.as_ref().map(|picture| &picture.view)
    }

    pub(crate) fn show(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some(picture) = &self.picture else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stretch"),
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &picture.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_magnification_shrinks_the_window_to_what_is_drawn() {
        assert_eq!(Magnification::from(2).shrink((1281, 801)), (640, 400));
        assert_eq!(Magnification::percent(150).shrink((1920, 1080)), (1280, 720));
        assert_eq!(Magnification::percent(175).shrink((1920, 1080)), (1098, 618));
        assert_eq!((Magnification::percent(0), Magnification::percent(9999).in_percent()), (Magnification::default(), LARGEST));
    }
}
