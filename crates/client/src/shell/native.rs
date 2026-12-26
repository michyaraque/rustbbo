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

const FIRST_SIZE: (u32, u32) = (1280, 800);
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

fn first_size(monitor: Option<((u32, u32), f64)>) -> (u32, u32) {
    let Some(((width, height), scale)) = monitor.filter(|&(_, scale)| scale > 1.0) else { return FIRST_SIZE };
    let side = |wanted: u32, most: u32| ((f64::from(wanted) * scale).round() as u32).min(most * 9 / 10).max(wanted);
    (side(FIRST_SIZE.0, width), side(FIRST_SIZE.1, height))
}

pub fn window_attributes(event_loop: &ActiveEventLoop) -> WindowAttributes {
    let monitor = event_loop.primary_monitor().map(|monitor| (monitor.size().into(), monitor.scale_factor()));
    let (width, height) = first_size(monitor);
    let attributes =
        Window::default_attributes().with_title(PRODUCT).with_window_icon(app_icon()).with_inner_size(PhysicalSize::new(width, height));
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

pub fn take_stats_override() -> Option<bool> {
    None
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

#[cfg(test)]
mod tests {
    use super::first_size;

    #[test]
    fn the_first_window_grows_with_the_scale_of_the_system_and_fits_in_the_monitor() {
        assert_eq!(first_size(None), (1280, 800));
        assert_eq!(first_size(Some(((1366, 768), 1.0))), (1280, 800));
        assert_eq!(first_size(Some(((1920, 1080), 1.25))), (1600, 972));
        assert_eq!(first_size(Some(((3840, 2160), 1.5))), (1920, 1200));
    }
}
