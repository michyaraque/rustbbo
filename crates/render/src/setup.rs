use crate::atlas::Atlas;
use crate::compose::Compositor;
use crate::filter::FilterTable;
use crate::instance::{Globals, Instance};
use crate::scene::ScenePass;
use crate::{Renderer, capture, compose, gpu_timer, zoom_proxy};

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
}
