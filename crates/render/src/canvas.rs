use crate::damage::{Damage, Placed};
use crate::prepare::Shown;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Redraw {
    #[default]
    Everything,
    OnlyChanges,
}

struct Picture {
    size: (u32, u32),
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

pub(crate) struct Canvas {
    layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    erase: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    picture: Option<Picture>,
    pub(crate) holds: Option<Shown>,
    pub(crate) damage: Damage,
    pub(crate) placed: Vec<Placed>,
    pub(crate) shown_placed: Vec<Placed>,
    pub(crate) runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) area: usize,
    pub(crate) batch: usize,
    pub(crate) range: std::ops::Range<u32>,
}

impl Canvas {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("canvas shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("canvas.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("canvas"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline = |label: &str, fragment: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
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
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let erase = pipeline("canvas erase", "fs_erase", &[]);
        let show = pipeline("canvas show", "fs_show", &[Some(&layout)]);
        Self {
            layout,
            format,
            erase,
            show,
            picture: None,
            holds: None,
            damage: Damage::default(),
            placed: Vec::new(),
            shown_placed: Vec::new(),
            runs: Vec::new(),
        }
    }

    pub(crate) fn release(&mut self) {
        self.picture = None;
        self.holds = None;
        self.damage.clear();
    }

    pub(crate) fn fit(&mut self, device: &wgpu::Device, (width, height): (u32, u32)) {
        let size = (width.max(1), height.max(1));
        if self.picture.as_ref().is_some_and(|p| p.size == size) {
            return;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("canvas"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        self.picture = Some(Picture { size, view, bind_group });
    }

    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        self.picture.as_ref().map(|picture| &picture.view)
    }

    pub(crate) fn erase(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.erase);
        pass.draw(0..3, 0..1);
    }

    pub(crate) fn copy_to(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::Texture) {
        let Some(picture) = &self.picture else { return };
        encoder.copy_texture_to_texture(picture.view.texture().as_image_copy(), target.as_image_copy(), target.size());
    }

    pub(crate) fn show(&self, pass: &mut wgpu::RenderPass) {
        let Some(picture) = &self.picture else { return };
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &picture.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
