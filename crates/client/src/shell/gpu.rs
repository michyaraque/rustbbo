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

pub const NO_ADAPTER: &str = "no graphics adapter";

pub async fn instance(api: GraphicsApi) -> wgpu::Instance {
    let descriptor = wgpu::InstanceDescriptor { backends: api.backends(), ..wgpu::InstanceDescriptor::new_without_display_handle() };
    wgpu::util::new_instance_with_webgpu_detection(descriptor).await
}

pub async fn adapter(instance: &wgpu::Instance, surface: &wgpu::Surface<'static>, api: GraphicsApi) -> Option<wgpu::Adapter> {
    let options = wgpu::RequestAdapterOptions { compatible_surface: Some(surface), ..Default::default() };
    instance.request_adapter(&options).await.map_err(|e| log::warn!("graphics {api:?}: {e}")).ok()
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
        for api in display.api.attempts() {
            let instance = instance(api).await;
            let surface = match instance.create_surface(window.clone()) {
                Ok(surface) => surface,
                Err(e) => {
                    log::warn!("graphics {api:?}: {e}");
                    continue;
                }
            };
            if let Some(adapter) = adapter(&instance, &surface, api).await {
                return Self::build(window, display, instance, surface, adapter).await;
            }
        }
        Err(NO_ADAPTER.into())
    }

    pub async fn build(
        window: Arc<Window>,
        display: Display,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        adapter: wgpu::Adapter,
    ) -> Result<Self, String> {
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let descriptor = wgpu::DeviceDescriptor { required_features: timestamps, required_limits: limits(&adapter), ..Default::default() };
        let (device, queue) = adapter.request_device(&descriptor).await.map_err(|e| format!("graphics device: {e}"))?;
        let mut config = surface.get_default_config(&adapter, 1, 1).ok_or("no surface format")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f) {
            config.format = f;
        }
        config.present_mode = present_mode(display.vsync);
        let mut renderer = Renderer::new(device, queue, config.format);
        renderer.clear_color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let info = adapter.get_info();
        let adapter = format!("{} ({:?})", info.name, info.backend);
        log::info!("graphics {adapter}, {:?}", config.present_mode);
        Ok(Self { instance, window, surface, config, renderer, adapter, interval: TICK })
    }

    pub fn succeed(&mut self, lost: Self) {
        let Self { surface, renderer, .. } = lost;
        drop(surface);
        self.renderer.inherit(renderer);
    }

    pub fn fit_window(&mut self) {
        let size = self.window.inner_size();
        self.resize(size.width, size.height);
        self.interval = host::refresh_interval(&self.window);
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
