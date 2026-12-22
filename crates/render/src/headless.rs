use std::sync::OnceLock;
use std::sync::mpsc::channel;
use std::time::Duration;

use crate::Renderer;
use crate::quad::DrawList;

impl Renderer {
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
        let (sender, mapped) = channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(PATIENCE) }).expect("the picture is drawn in time");
        mapped.recv_timeout(PATIENCE).expect("the readback is answered").expect("the readback is mapped");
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

const PATIENCE: Duration = Duration::from_secs(30);

type Graphics = (wgpu::Device, wgpu::Queue);

// Never one device per caller: NVIDIA's Vulkan driver deadlocks when a thread that opened graphics ends while another opens a device.
static GRAPHICS: OnceLock<Option<Graphics>> = OnceLock::new();

pub fn headless() -> Option<Renderer> {
    let (device, queue) = GRAPHICS.get_or_init(open).clone()?;
    Some(Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm))
}

pub fn headless_alone() -> Option<Renderer> {
    let backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::all() };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let software = wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() };
    let (device, queue) = device_of(&instance, &software)?;
    Some(Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm))
}

fn open() -> Option<Graphics> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    device_of(&instance, &wgpu::RequestAdapterOptions::default())
}

fn device_of(instance: &wgpu::Instance, options: &wgpu::RequestAdapterOptions) -> Option<Graphics> {
    let adapter = pollster_block(instance.request_adapter(options)).ok()?;
    pollster_block(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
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
