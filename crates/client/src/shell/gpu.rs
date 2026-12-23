use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use render::{DrawList, Hardware, Redraw, Renderer, device_request, instance_request};
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use super::attempts::{Attempts, identity};
use super::host;
use super::stages::{Accepts, Stage, stages};
use crate::engine::options::{Display, GraphicsApi};
use crate::host::Adapter;

pub const TICK: Duration = Duration::from_micros(16_667);

pub struct Gpu {
    instance: wgpu::Instance,
    backend: wgpu::Backend,
    pub adapter: Adapter,
    pub is_configured: bool,
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
    pub interval: Duration,
}

pub fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync }
}

const NO_ADAPTER: &str = "no graphics adapter";
const CARD_MISSING: &str = "only software rendering is there yet";

async fn instance(backends: wgpu::Backends, screen: OwnedDisplayHandle) -> wgpu::Instance {
    let descriptor = instance_request(backends).with_display_handle(Box::new(screen));
    wgpu::util::new_instance_with_webgpu_detection(descriptor).await
}

#[cfg(not(target_family = "wasm"))]
async fn adapters(instance: &wgpu::Instance, _surface: &wgpu::Surface<'static>, backends: wgpu::Backends) -> Vec<wgpu::Adapter> {
    instance.enumerate_adapters(backends).await
}

#[cfg(target_family = "wasm")]
async fn adapters(instance: &wgpu::Instance, surface: &wgpu::Surface<'static>, _backends: wgpu::Backends) -> Vec<wgpu::Adapter> {
    let options = wgpu::RequestAdapterOptions { compatible_surface: Some(surface), ..Default::default() };
    instance.request_adapter(&options).await.into_iter().collect()
}

fn api_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Vulkan => GraphicsApi::Vulkan.name(),
        wgpu::Backend::Dx12 => GraphicsApi::Dx12.name(),
        wgpu::Backend::Metal => GraphicsApi::Metal.name(),
        wgpu::Backend::Gl => GraphicsApi::OpenGl.name(),
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        wgpu::Backend::Noop => "none",
    }
}

fn settled<T>(answer: impl Future<Output = T>) -> Option<T> {
    match std::pin::pin!(answer).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

async fn checked<T>(device: &wgpu::Device, work: impl FnOnce() -> T) -> Result<T, String> {
    let scopes = [wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation]
        .map(|filter| device.push_error_scope(filter));
    let done = work();
    let mut refused = None;
    for scope in scopes.into_iter().rev() {
        refused = scope.pop().await.or(refused);
    }
    refused.map_or(Ok(done), |e| Err(e.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    Picture,
    Device,
}

pub struct Opening<'a> {
    pub window: Arc<Window>,
    pub screen: OwnedDisplayHandle,
    pub display: Display,
    pub attempts: &'a mut Attempts,
    pub accepts: Accepts,
    pub proof: Proof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    Trusted,
    Avoided,
}

impl Opening<'_> {
    pub async fn run(mut self, surface: impl AsyncFn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, String>) -> Result<Gpu, String> {
        let stages = stages(self.display.api, self.attempts.worked());
        let mut reason = NO_ADAPTER.to_string();
        for (pass, stage) in [Pass::Trusted, Pass::Avoided].into_iter().flat_map(|pass| stages.iter().map(move |stage| (pass, stage))) {
            if let Some(gpu) = self.search(pass, stage, &surface, &mut reason).await {
                return Ok(gpu);
            }
        }
        self.attempts.end();
        Err(reason)
    }

    async fn search(
        &mut self,
        pass: Pass,
        stage: &Stage,
        surface: &impl AsyncFn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, String>,
        reason: &mut String,
    ) -> Option<Gpu> {
        let is_avoided = self.attempts.avoids(stage.name);
        if (pass == Pass::Trusted && is_avoided) || (pass == Pass::Avoided && self.attempts.is_clean()) {
            return None;
        }
        self.attempts.begin(stage, "");
        let instance = instance(stage.backends, self.screen.clone()).await;
        let mut offered = match surface(&instance).await {
            Ok(surface) => Some(surface),
            Err(e) => {
                log::info!("graphics, {}: {e}", stage.name);
                return None;
            }
        };
        let mut found = adapters(&instance, offered.as_ref()?, stage.backends).await;
        found.sort_by_key(|adapter| Hardware::of(&adapter.get_info()) == Hardware::Software);
        for adapter in found {
            let info = adapter.get_info();
            let (hardware, identity) = (Hardware::of(&info), identity(&info));
            log::info!("graphics, {}: found {hardware:?} {identity}", stage.name);
            if !stage.accepts.takes(hardware) {
                continue;
            }
            if !self.accepts.takes(hardware) {
                *reason = CARD_MISSING.to_string();
                continue;
            }
            if (is_avoided || self.attempts.avoids(&identity)) != (pass == Pass::Avoided) {
                continue;
            }
            self.attempts.begin(stage, &identity);
            let surface = match offered.take() {
                Some(surface) => surface,
                None => surface(&instance).await.ok()?,
            };
            match self.build(instance.clone(), surface, adapter).await {
                Ok(gpu) => return Some(gpu),
                Err(e) => {
                    log::warn!("graphics, {}: {identity} does not work: {e}", stage.name);
                    *reason = e;
                }
            }
        }
        None
    }

    async fn build(&self, instance: wgpu::Instance, surface: wgpu::Surface<'static>, adapter: wgpu::Adapter) -> Result<Gpu, String> {
        let mut config = surface.get_default_config(&adapter, 1, 1).ok_or("no surface format")?;
        let (device, queue) = adapter.request_device(&device_request(&adapter)).await.map_err(|e| format!("graphics device: {e}"))?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f) {
            config.format = f;
        }
        config.present_mode = present_mode(self.display.vsync);
        let mut renderer = checked(&device, || Renderer::new(device.clone(), queue, config.format)).await?;
        let info = adapter.get_info();
        let adapter = Adapter { hardware: Hardware::of(&info), api: api_name(info.backend), name: info.name };
        let is_slow = adapter.hardware == Hardware::Software || (info.backend == wgpu::Backend::Gl && !platform::RUNS_IN_A_PAGE);
        if is_slow && caps.usages.contains(wgpu::TextureUsages::COPY_DST) {
            config.usage |= wgpu::TextureUsages::COPY_DST;
        }
        renderer.redraw_only(if is_slow { Redraw::OnlyChanges } else { Redraw::Everything });
        log::info!("graphics {adapter}, {:?}, {:?}", config.present_mode, config.format);
        let mut gpu = Gpu {
            backend: info.backend,
            window: self.window.clone(),
            is_configured: false,
            interval: TICK,
            instance,
            surface,
            config,
            renderer,
            adapter,
        };
        if self.proof == Proof::Picture {
            gpu.show_nothing().await?;
        }
        Ok(gpu)
    }
}

impl Gpu {
    async fn show_nothing(&mut self) -> Result<(), String> {
        self.fit_window();
        if !self.is_configured {
            return Err("the window takes no pictures".into());
        }
        let device = self.renderer.device.clone();
        let size = (self.config.width, self.config.height);
        checked(&device, || match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(picture) | wgpu::CurrentSurfaceTexture::Suboptimal(picture) => {
                let view = picture.texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer.render(&view, size, 1, &DrawList::default());
                self.renderer.queue.present(picture);
                Ok(())
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation => Err("the window gave no picture".to_string()),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Occluded | wgpu::CurrentSurfaceTexture::Timeout => Ok(()),
        })
        .await??;
        self.renderer.invalidate();
        if self.renderer.is_lost() { Err("the graphics device was lost".into()) } else { Ok(()) }
    }

    pub fn backend(&self) -> wgpu::Backend {
        self.backend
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
        let scope = self.renderer.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(&self.renderer.device, &self.config);
        let refused = settled(scope.pop()).flatten();
        if let Some(e) = &refused {
            log::warn!("surface not configured: {e}");
        }
        self.is_configured = refused.is_none() && !self.renderer.is_lost();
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
