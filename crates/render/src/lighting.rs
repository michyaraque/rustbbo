use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};

use crate::instance::Globals;
use crate::lamps::{self, LampInstance, MOST_LAMPS};
use crate::quad::{Blend, Quad};
use crate::relief::{Ground, Relief};
use crate::scene::Scene;
use crate::silhouettes::{Cell, MOST_CASTERS, Placement, SIDE, Silhouettes};


pub(crate) const POSITIONS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUTLINES: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
const COLORS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SHRINK: u32 = 4;
const ART_PIXELS: f32 = 32.0;
const LARGEST_STEP: u32 = 8;
const SHARED_BY: u32 = 2;
const DEPTHS: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const ORDERS: f32 = 1_048_576.0;
const DRAWN_TOGETHER: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Projection {
    pub focus: [f32; 3],
    pub at: [f32; 2],
    pub axes: [[f32; 2]; 3],
}

impl Projection {
    pub fn project(&self, [x, y, z]: [f32; 3]) -> [f32; 2] {
        let from = [x - self.focus[0], y - self.focus[1], z - self.focus[2]];
        std::array::from_fn(|i| self.at[i] + (0..3).map(|axis| self.axes[axis][i] * from[axis]).sum::<f32>())
    }

    pub(crate) fn relative(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [x - self.focus[0], y - self.focus[1], z - self.focus[2]]
    }

    fn tile(&self) -> f32 {
        let [x, y, _] = self.axes;
        (x[0] - y[0]).hypot(x[1] - y[1]) * std::f32::consts::FRAC_1_SQRT_2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Facing {
    #[default]
    Nowhere,
    Up,
    X,
    Y,
    Viewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Surface {
    facing: Facing,
    at: [f32; 3],
    shines: bool,
}

impl Surface {
    pub const UNLIT: Self = Self { facing: Facing::Nowhere, at: [0.0; 3], shines: false };

    pub const fn floor(at: [f32; 3]) -> Self {
        Self { facing: Facing::Up, at, shines: false }
    }

    pub const fn facing_x(at: [f32; 3]) -> Self {
        Self { facing: Facing::X, at, shines: false }
    }

    pub const fn facing_y(at: [f32; 3]) -> Self {
        Self { facing: Facing::Y, at, shines: false }
    }

    pub const fn upright(at: [f32; 3]) -> Self {
        Self { facing: Facing::Viewer, at, shines: false }
    }

    pub const fn shining(self) -> Self {
        Self { shines: true, ..self }
    }

    fn placed(&self, projection: &Projection, order: usize) -> PlacedSurface {
        let kind = match self.facing {
            Facing::Nowhere => 0.0,
            Facing::Up => 1.0,
            Facing::X => 2.0,
            Facing::Y => 3.0,
            Facing::Viewer => 4.0,
        };
        let [x, y, z] = projection.relative(self.at);
        PlacedSurface { at: [x, y, z, if self.shines { -kind } else { kind }], order: 1.0 - (order + 1) as f32 / ORDERS }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub tint: [f32; 3],
    pub vignette: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Self { brightness: 1.0, contrast: 1.0, saturation: 1.0, tint: [1.0; 3], vignette: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lighting {
    pub projection: Projection,
    pub ambient: [f32; 3],
    pub outside: [f32; 3],
    pub halo: f32,
    pub contact: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct PlacedSurface {
    at: [f32; 4],
    order: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct View {
    at: [f32; 4],
    axes: [[f32; 4]; 3],
    ambient: [f32; 4],
    tint: [f32; 4],
    grade: [f32; 4],
    size: [f32; 4],
    outside: [f32; 4],
    relief: [f32; 4],
    levels: [f32; 4],
    cells: [Cell; MOST_CASTERS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Colors,
    Light { step: u32 },
}

#[derive(Debug, Default)]
pub(crate) struct Staged {
    surfaces: Vec<PlacedSurface>,
    quads: Vec<Option<usize>>,
    glowing: Vec<Range<u32>>,
    lamps: Vec<LampInstance>,
    silhouettes: Silhouettes,
    relief: Option<Arc<Relief>>,
}

impl Staged {
    pub(crate) fn clear(&mut self) {
        self.surfaces.clear();
        self.lamps.clear();
        self.silhouettes.clear();
        self.quads.clear();
        self.glowing.clear();
        self.relief = None;
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        let same_relief = match (&self.relief, &other.relief) {
            (Some(own), Some(other)) => Arc::ptr_eq(own, other),
            (own, other) => own.is_none() && other.is_none(),
        };
        same_relief && self.lamps == other.lamps && self.silhouettes == other.silhouettes && self.surfaces == other.surfaces
    }

    pub(crate) fn surface(&mut self, projection: &Projection, surface: Surface, quad: Option<usize>, blend: Blend) {
        let index = self.surfaces.len() as u32;
        match self.glowing.last_mut() {
            _ if blend != Blend::Add => {}
            Some(run) if run.end == index => run.end += 1,
            _ => self.glowing.push(index..index + 1),
        }
        self.surfaces.push(surface.placed(projection, self.surfaces.len()));
        self.quads.push(quad);
    }

    pub(crate) fn light(&mut self, projection: &Projection, turned: Option<([f32; 2], f32)>, scene: &Scene, quads: &[Quad]) {
        self.relief = scene.relief.clone();
        let own = quads.get(scene.quads.clone()).unwrap_or_default();
        self.silhouettes.arrange(projection, turned, &scene.casters, own, &scene.casts, self.quads.drain(..));
        let (cells, relief) = (&self.silhouettes.cells, self.relief.as_deref());
        let lamps = scene.lamps.iter().take(MOST_LAMPS);
        self.lamps.extend(lamps.map(|lamp| LampInstance::of(lamp, projection, &scene.casters, cells, relief)));
    }
}

struct Targets {
    size: (u32, u32),
    zoom: u32,
    work: Work,
    room: wgpu::TextureView,
    place: wgpu::TextureView,
    depth: wgpu::TextureView,
    light: wgpu::TextureView,
    glow: wgpu::TextureView,
    halos: [[wgpu::TextureView; 2]; 2],
    lamps: wgpu::BindGroup,
    shrink: [wgpu::BindGroup; 2],
    across: [wgpu::BindGroup; 2],
    down: [wgpu::BindGroup; 2],
    show: wgpu::BindGroup,
}

struct Pipelines {
    place: wgpu::RenderPipeline,
    faint: wgpu::RenderPipeline,
    outline: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
}

struct Growing {
    buffer: wgpu::Buffer,
    label: &'static str,
}

impl Growing {
    fn new(device: &wgpu::Device, label: &'static str, size: u64) -> Self {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        Self { buffer: device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false }), label }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) {
        let needed = bytes.len() as u64;
        if needed > self.buffer.size() {
            *self = Self::new(device, self.label, needed.next_power_of_two());
        }
        if needed > 0 {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
    }
}

pub(crate) struct QuadLayouts<'a> {
    pub(crate) globals: &'a wgpu::BindGroupLayout,
    pub(crate) pages: &'a wgpu::BindGroupLayout,
    pub(crate) filters: &'a wgpu::Buffer,
}

pub(crate) struct QuadSource<'a> {
    pub(crate) pages: &'a wgpu::BindGroup,
    pub(crate) instances: &'a wgpu::Buffer,
    pub(crate) range: Range<u32>,
}

impl Lighting {
    fn step(&self) -> u32 {
        let art_pixel = (self.projection.axes[0][0].abs() / ART_PIXELS) as u32;
        let step = art_pixel.checked_ilog2().map_or(1, |power| SHARED_BY << power);
        step.min(LARGEST_STEP)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pub(crate) size: (u32, u32),
    pub(crate) zoom: u32,
    pub(crate) turned: Option<([f32; 2], f32)>,
}

pub(crate) struct LightPass {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pipelines: Pipelines,
    view: wgpu::Buffer,
    view_bg: wgpu::BindGroup,
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    surfaces: Growing,
    lamps: Growing,
    lit: u32,
    glowing: Vec<Range<u32>>,
    casts: bool,
    empty: wgpu::TextureView,
    ground: Ground,
    outlines: Option<wgpu::TextureView>,
    placements: Growing,
    format: wgpu::TextureFormat,
    targets: Option<Targets>,
}

fn texture(device: &wgpu::Device, label: &str, format: wgpu::TextureFormat, (width, height): (u32, u32)) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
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

fn uniform(device: &wgpu::Device, label: &str, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

const ADDED: wgpu::BlendState = wgpu::BlendState {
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
};

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

struct Recipe<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    entries: (&'a str, &'a str),
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    target: (wgpu::TextureFormat, Option<wgpu::BlendState>),
    depth: Option<wgpu::DepthStencilState>,
}

impl Recipe<'_> {
    fn build(self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let (format, blend) = self.target;
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(self.layout),
            vertex: wgpu::VertexState {
                module: self.module,
                entry_point: Some(self.entries.0),
                compilation_options: Default::default(),
                buffers: self.buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: self.module,
                entry_point: Some(self.entries.1),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: self.depth,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl LightPass {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, quads: &QuadLayouts) -> Self {
        let module = |label: &str, source: &'static str| {
            device
                .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) })
        };
        let placed = module("placed quads", concat!(include_str!("shader.wgsl"), include_str!("placed.wgsl")));
        let lit = module("lighting", include_str!("lighting.wgsl"));
        let image = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let sampled = wgpu::BindGroupLayoutEntry {
            binding: 7,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let entries = [uniform_entry(0, both), image(1), image(2), image(3), image(4), image(5), image(6), sampled, image(8), image(9)];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("lighting"), entries: &entries });
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("placed view"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let pipeline_layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let quad_layout = pipeline_layout("placed quads", &[Some(quads.globals), Some(quads.pages), Some(&view_layout)]);
        let full_layout = pipeline_layout("lighting", &[Some(&layout)]);
        let surface = wgpu::vertex_attr_array![12 => Float32x4, 13 => Float32];
        let per_instance = |stride: usize, attributes| {
            Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: wgpu::VertexStepMode::Instance, attributes })
        };
        let quad_buffers = [
            per_instance(std::mem::size_of::<crate::Instance>(), &crate::instance::ATTRIBUTES),
            per_instance(std::mem::size_of::<PlacedSurface>(), &surface),
        ];
        let placement = wgpu::vertex_attr_array![12 => Float32x4];
        let outline_buffers = [
            per_instance(std::mem::size_of::<crate::Instance>(), &crate::instance::ATTRIBUTES),
            per_instance(std::mem::size_of::<Placement>(), &placement),
        ];
        let lamp_buffers = [per_instance(std::mem::size_of::<LampInstance>(), &lamps::ATTRIBUTES)];
        let quad = |label, entries, target, depth| {
            Recipe { label, layout: &quad_layout, module: &placed, entries, buffers: &quad_buffers, target, depth }.build(device)
        };
        let full = |label, fragment, format| {
            Recipe { label, layout: &full_layout, module: &lit, entries: ("vs_full", fragment), buffers: &[], target: (format, None), depth: None }
                .build(device)
        };
        let on_top = |writes: bool| wgpu::DepthStencilState {
            format: DEPTHS,
            depth_write_enabled: Some(writes),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let pipelines = Pipelines {
            outline: Recipe {
                label: "outlines",
                layout: &quad_layout,
                module: &placed,
                entries: ("vs_outline", "fs_outline"),
                buffers: &outline_buffers,
                target: (OUTLINES, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
                depth: None,
            }
            .build(device),
            place: quad("places", ("vs_placed", "fs_place"), (POSITIONS, None), Some(on_top(true))),
            faint: quad("faint places", ("vs_faint", "fs_faint"), (POSITIONS, None), Some(on_top(true))),
            glow: quad("glow", ("vs_placed", "fs_glow"), (COLORS, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)), Some(on_top(false))),
            lamps: Recipe {
                label: "lamps",
                layout: &full_layout,
                module: &lit,
                entries: ("vs_lamp", "fs_lamp"),
                buffers: &lamp_buffers,
                target: (POSITIONS, Some(ADDED)),
                depth: None,
            }
            .build(device),
            shrink: full("halo shrink", "fs_shrink", POSITIONS),
            across: full("halo across", "fs_across", POSITIONS),
            down: full("halo down", "fs_down", POSITIONS),
            show: full("lighting show", "fs_show", format),
        };
        let view = uniform(device, "lighting view", std::mem::size_of::<View>());
        let view_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("placed view"),
            layout: &view_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let globals = uniform(device, "placed globals", std::mem::size_of::<Globals>());
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("placed globals"),
            layout: quads.globals,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: quads.filters.as_entire_binding() },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("halos"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            sampler,
            pipelines,
            view,
            view_bg,
            globals,
            globals_bg,
            surfaces: Growing::new(device, "surfaces", 65_536),
            lamps: Growing::new(device, "lamps", (std::mem::size_of::<LampInstance>() * MOST_LAMPS) as u64),
            lit: 0,
            glowing: Vec::new(),
            casts: false,
            ground: Ground::new(device, (1, 1)),
            outlines: None,
            placements: Growing::new(device, "placements", 65_536),
            empty: texture(device, "no light", COLORS, (1, 1)),
            format,
            targets: None,
        }
    }

    pub(crate) fn release(&mut self) {
        self.targets = None;
        self.outlines = None;
    }

    fn bind(&self, device: &wgpu::Device, images: [&wgpu::TextureView; 6]) -> wgpu::BindGroup {
        let outlines = self.outlines.as_ref().unwrap_or(&self.empty);
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: self.view.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&self.ground.view) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(outlines) },
        ];
        entries.extend(
            (1..).zip(images).map(|(binding, view)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }),
        );
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lighting"), layout: &self.layout, entries: &entries })
    }

    fn fit(&mut self, device: &wgpu::Device, size: (u32, u32), zoom: u32, work: Work) {
        if self.targets.as_ref().is_some_and(|t| (t.size, t.zoom, t.work) == (size, zoom, work)) {
            return;
        }
        let small = match work {
            Work::Light { .. } => (size.0.div_ceil(zoom), size.1.div_ceil(zoom)),
            Work::Colors => (1, 1),
        };
        let step = if let Work::Light { step } = work { step } else { 1 };
        let shrunk = |by: u32| (small.0.div_ceil(by), small.1.div_ceil(by));
        let halo = |by: u32| [(); 2].map(|()| texture(device, "halo", POSITIONS, shrunk(by)));
        let room = texture(device, "unlit room", self.format, size);
        let place = texture(device, "places", POSITIONS, small);
        let depth = texture(device, "depths of the places", DEPTHS, small);
        let light = texture(device, "light", POSITIONS, shrunk(step));
        let glow = texture(device, "glow", COLORS, small);
        let halos = [halo(SHRINK), halo(SHRINK * SHRINK)];
        let none = &self.empty;
        let from = |source: &wgpu::TextureView| self.bind(device, [none, none, none, source, none, none]);
        self.targets = Some(Targets {
            size,
            zoom,
            work,
            lamps: self.bind(device, [none, &place, none, none, none, none]),
            shrink: [from(&glow), from(&halos[0][0])],
            across: [from(&halos[0][0]), from(&halos[1][0])],
            down: [from(&halos[0][1]), from(&halos[1][1])],
            show: self.bind(device, [&room, &place, &light, &glow, &halos[0][0], &halos[1][0]]),
            room,
            place,
            depth,
            light,
            glow,
            halos,
        });
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: Frame,
        lighting: Option<&Lighting>,
        grade: Option<&Grade>,
        staged: &Staged,
    ) {
        let zoom = frame.zoom.max(1);
        if let Some(relief) = staged.relief.as_ref() {
            if !self.ground.fits(relief) {
                self.ground = Ground::new(device, relief.size);
                self.targets = None;
            }
            self.ground.write(queue, relief);
        }
        if lighting.is_some() && self.outlines.is_none() {
            self.outlines = Some(texture(device, "outlines", OUTLINES, (SIDE, SIDE)));
            self.targets = None;
        }
        let step = lighting.map_or(1, Lighting::step);
        self.fit(device, frame.size, zoom, if lighting.is_some() { Work::Light { step } } else { Work::Colors });
        let small = [frame.size.0, frame.size.1].map(|side| side.max(1).div_ceil(zoom) as f32);
        let (projection, ambient, halo) = lighting.map_or_else(Default::default, |l| (l.projection, l.ambient, l.halo));
        let contact = lighting.map_or(0.0, |l| l.contact);
        let [outside_r, outside_g, outside_b] = lighting.map_or([1.0; 3], |l| l.outside);
        let Grade { brightness, contrast, saturation, tint: [r, g, b], vignette } = grade.copied().unwrap_or_default();
        let mut view = View {
            at: [projection.at[0], projection.at[1], projection.tile(), contact],
            axes: projection.axes.map(|[x, y]| [x, y, 0.0, 0.0]),
            ambient: [ambient[0], ambient[1], ambient[2], halo],
            tint: [r, g, b, 1.0],
            grade: [brightness, contrast, saturation, vignette],
            size: [small[0], small[1], zoom as f32, step as f32],
            outside: [outside_r, outside_g, outside_b, 1.0],
            relief: [0.0; 4],
            levels: [0.0; 4],
            cells: [Cell::zeroed(); MOST_CASTERS],
        };
        view.cells[..staged.silhouettes.cells.len()].copy_from_slice(&staged.silhouettes.cells);
        if let Some(relief) = &staged.relief {
            let [x, y, lowest] = projection.relative([relief.corner[0], relief.corner[1], relief.lowest]);
            let per_tile = |side: u32| relief.cells_per_tile / side.max(1) as f32;
            view.relief = [x, y, per_tile(relief.size.0), per_tile(relief.size.1)];
            view.levels = [lowest, relief.span, 1.0, 0.0];
        }
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&view));
        let (pivot, scale) = frame.turned.unwrap_or(([0.0; 2], 1.0));
        let globals = Globals { scale: small.map(|side| 2.0 * scale / side), offset: pivot.map(|at| at * (1.0 / scale - 1.0)) };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.surfaces.write(device, queue, bytemuck::cast_slice(&staged.surfaces));
        self.placements.write(device, queue, bytemuck::cast_slice(&staged.silhouettes.placements));
        self.casts = !staged.silhouettes.cells.is_empty();
        self.lamps.write(device, queue, bytemuck::cast_slice(&staged.lamps));
        self.lit = staged.lamps.len() as u32;
        self.glowing.clone_from(&staged.glowing);
    }

    pub(crate) fn room_target(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.room)
    }

    pub(crate) fn run(&self, encoder: &mut wgpu::CommandEncoder, quads: &QuadSource) {
        let Some(t) = self.targets.as_ref().filter(|t| matches!(t.work, Work::Light { .. })) else { return };
        let bind = |pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline, own: &Growing| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_bind_group(1, quads.pages, &[]);
            pass.set_bind_group(2, &self.view_bg, &[]);
            pass.set_vertex_buffer(0, quads.instances.slice(..));
            pass.set_vertex_buffer(1, own.buffer.slice(..));
        };
        let mut pass = begin(encoder, "places", &t.place, Some((&t.depth, wgpu::LoadOp::Clear(1.0))));
        bind(&mut pass, &self.pipelines.place, &self.surfaces);
        for first in quads.range.clone().step_by(DRAWN_TOGETHER as usize).rev() {
            pass.draw(0..6, first..(first + DRAWN_TOGETHER).min(quads.range.end));
        }
        pass.set_pipeline(&self.pipelines.faint);
        pass.draw(0..6, quads.range.clone());
        drop(pass);
        let mut pass = begin(encoder, "glow", &t.glow, Some((&t.depth, wgpu::LoadOp::Load)));
        bind(&mut pass, &self.pipelines.glow, &self.surfaces);
        for run in &self.glowing {
            pass.draw(0..6, run.clone());
        }
        drop(pass);
        if let Some(outlines) = self.outlines.as_ref().filter(|_| self.casts) {
            let mut pass = begin(encoder, "outlines", outlines, None);
            bind(&mut pass, &self.pipelines.outline, &self.placements);
            pass.draw(0..6, quads.range.clone());
        }
        let mut pass = begin(encoder, "lamps", &t.light, None);
        if self.lit > 0 {
            pass.set_pipeline(&self.pipelines.lamps);
            pass.set_bind_group(0, &t.lamps, &[]);
            pass.set_vertex_buffer(0, self.lamps.buffer.slice(..));
            pass.draw(0..6, 0..self.lit);
        }
        drop(pass);
        if self.glowing.is_empty() {
            t.halos.iter().for_each(|halo| drop(begin(encoder, "no halo", &halo[0], None)));
            return;
        }
        let mut full = |target: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            let mut pass = begin(encoder, "halo", target, None);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        for level in 0..t.halos.len() {
            full(&t.halos[level][0], &self.pipelines.shrink, &t.shrink[level]);
            full(&t.halos[level][1], &self.pipelines.across, &t.across[level]);
            full(&t.halos[level][0], &self.pipelines.down, &t.down[level]);
        }
    }

    pub(crate) fn show(&self, pass: &mut wgpu::RenderPass) {
        let Some(t) = &self.targets else { return };
        pass.set_pipeline(&self.pipelines.show);
        pass.set_bind_group(0, &t.show, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    depth: Option<(&wgpu::TextureView, wgpu::LoadOp<f32>)>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: depth.map(|(view, load)| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Projection = Projection { focus: [2.0, 2.0, 0.0], at: [100.0, 80.0], axes: [[32.0, 16.0], [-32.0, 16.0], [0.0, -32.0]] };

    #[test]
    fn a_place_of_the_room_falls_on_its_pixel() {
        assert_eq!(ROOM.project([2.0, 2.0, 0.0]), [100.0, 80.0]);
        assert_eq!(ROOM.project([3.0, 2.0, 1.0]), [132.0, 64.0]);
        assert!((ROOM.tile() - 45.25).abs() < 0.01);
    }
}
