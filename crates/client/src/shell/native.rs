use std::time::Duration;

use platform::task;
use winit::dpi::PhysicalSize;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Fullscreen, Icon, Window, WindowAttributes};

use super::app::App;
use super::gpu::TICK;
#[cfg(all(unix, not(target_os = "macos")))]
use super::windowing::Windowing;
use super::{PRODUCT, Pacing};
use crate::engine::Engine;
use crate::host::Settings;

pub const PACING: Pacing = Pacing::Clock;

const LOSE_GRAPHICS: &str = "demo.lose_graphics";
const APP_ICON: &[u8] = include_bytes!("../../branding/icon.png");
#[cfg(all(unix, not(target_os = "macos")))]
const APP_ID: &str = "rustbbo";
#[cfg(windows)]
const APP_ICON_RESOURCE: u16 = 1;

pub fn app_icon() -> Option<Icon> {
    #[cfg(windows)]
    {
        use winit::platform::windows::IconExtWindows;
        if let Ok(icon) = Icon::from_resource(APP_ICON_RESOURCE, None) {
            return Some(icon);
        }
    }
    let image = assets::image::decode_png(APP_ICON).ok()?;
    Icon::from_rgba(image.pixels, image.width, image.height).ok()
}

pub fn window_attributes() -> WindowAttributes {
    let attributes =
        Window::default_attributes().with_title(PRODUCT).with_window_icon(app_icon()).with_inner_size(PhysicalSize::new(1280, 800));
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes.with_taskbar_icon(app_icon())
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let attributes = {
        use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
        let attributes = WindowAttributesExtWayland::with_name(attributes, APP_ID, "");
        WindowAttributesExtX11::with_name(attributes, APP_ID, APP_ID)
    };
    attributes
}

pub fn complete(work: impl Future<Output = ()> + 'static) {
    task::block_on(work);
}

fn millihertz(window: &Window) -> Option<u32> {
    window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).filter(|&mhz| mhz > 0)
}

pub fn refresh_rate(window: &Window) -> Option<u32> {
    millihertz(window).map(|mhz| (mhz + 500) / 1000)
}

pub fn refresh_interval(window: &Window) -> Duration {
    millihertz(window).map_or(TICK, |mhz| Duration::from_nanos(1_000_000_000_000 / mhz as u64))
}

pub struct FullscreenSwitch;

impl FullscreenSwitch {
    pub fn new() -> Self {
        Self
    }

    pub fn follow(&mut self, window: &Window, wanted: &mut bool) {
        if *wanted != window.fullscreen().is_some() {
            window.set_fullscreen(wanted.then_some(Fullscreen::Borderless(None)));
        }
    }
}

pub fn rehearse_loss(settings: &Settings, device: &wgpu::Device) {
    let asked = settings.variables.iter().find_map(|line| line.strip_prefix(LOSE_GRAPHICS)?.strip_prefix('='));
    let Some(after) = asked.filter(|_| settings.demo).and_then(|seconds| seconds.parse().ok()).map(Duration::from_secs) else { return };
    let device = device.clone();
    task::spawn("lose graphics", async move || {
        std::thread::sleep(after);
        device.destroy();
        let _ = device.poll(wgpu::PollType::Poll);
    });
}

pub fn quit(event_loop: &ActiveEventLoop) {
    event_loop.exit();
}

pub fn run(engine: Engine, settings: Settings) {
    platform::program::read_ahead();
    let mut app = App::new(engine, settings);
    let mut event_loop = EventLoop::builder();
    #[cfg(all(unix, not(target_os = "macos")))]
    if app.windowing() == Windowing::X11 {
        use winit::platform::x11::EventLoopBuilderExtX11;
        event_loop.with_x11();
    }
    let event_loop = event_loop.build().expect("event loop");
    event_loop.run_app(&mut app).expect("run app");
}
