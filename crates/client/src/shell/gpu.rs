use std::sync::Arc;
use std::time::Duration;

use render::Renderer;
use winit::window::Window;

use super::host;
use crate::engine::options::{Display, GraphicsApi};

pub const TICK: Duration = Duration::from_micros(16_667);

pub struct Gpu {
    instance: wgpu::Instance,
    pub adapter: String,
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
    pub interval: Duration,
}

pub fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync }
}

async fn graphics(window: &Arc<Window>, api: GraphicsApi) -> Option<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter)> {
    let descriptor = wgpu::InstanceDescriptor { backends: api.backends(), ..wgpu::InstanceDescriptor::new_without_display_handle() };
    let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
    let surface = instance.create_surface(window.clone()).map_err(|e| log::warn!("graphics {api:?}: {e}")).ok()?;
    let options = wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() };
    let adapter = instance.request_adapter(&options).await.map_err(|e| log::warn!("graphics {api:?}: {e}")).ok()?;
    Some((instance, surface, adapter))
}

fn limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    if cfg!(target_family = "wasm") && adapter.get_info().backend == wgpu::Backend::Gl {
        wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
    } else {
        wgpu::Limits::default()
    }
}

impl Gpu {
    pub async fn open(window: Arc<Window>, display: Display) -> Result<Self, String> {
        let chosen = match graphics(&window, display.api).await {
            Some(chosen) => Some(chosen),
            None => graphics(&window, GraphicsApi::Automatic).await,
        };
        let (instance, surface, adapter) = chosen.ok_or("no graphics adapter")?;
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let descriptor = wgpu::DeviceDescriptor { required_features: timestamps, required_limits: limits(&adapter), ..Default::default() };
        let (device, queue) = adapter.request_device(&descriptor).await.map_err(|e| format!("graphics device: {e}"))?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("no surface format")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f) {
            config.format = f;
        }
        config.present_mode = present_mode(display.vsync);
        surface.configure(&device, &config);
        let mut renderer = Renderer::new(device, queue, config.format);
        renderer.clear_color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let info = adapter.get_info();
        let adapter = format!("{} ({:?})", info.name, info.backend);
        log::info!("graphics {adapter}, {:?}", config.present_mode);
        let interval = host::refresh_interval(&window);
        Ok(Self { instance, window, surface, config, renderer, adapter, interval })
    }

    pub fn reconfigure(&mut self) {
        self.surface.configure(&self.renderer.device, &self.config);
        self.renderer.invalidate();
    }

    pub fn recreate(&mut self) {
        match self.instance.create_surface(self.window.clone()) {
            Ok(surface) => self.surface = surface,
            Err(e) => log::warn!("new surface: {e}"),
        }
        self.reconfigure();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.reconfigure();
    }
}
