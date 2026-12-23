use std::path::PathBuf;
use std::time::Duration;

use platform::notice::{Failure, failed};
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, UrlSearchParams};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};
use winit::window::{Fullscreen, Icon, Window, WindowAttributes};

use super::app::App;
use super::{PRODUCT, Pacing};
use crate::content::DEFAULT_CLIENT_ASSETS;
use crate::engine::Engine;
use crate::host::Settings;
use crate::modules;

pub const PACING: Pacing = Pacing::Display;

const CANVAS: &str = "screen";
const GAMEDATA: &str = "gamedata";
const STORAGE: &str = "browser";

pub fn app_icon() -> Option<Icon> {
    None
}

fn canvas() -> Option<HtmlCanvasElement> {
    web_sys::window()?.document()?.get_element_by_id(CANVAS)?.dyn_into().ok()
}

pub fn window_attributes(_event_loop: &ActiveEventLoop) -> WindowAttributes {
    Window::default_attributes().with_title(PRODUCT).with_canvas(canvas()).with_prevent_default(false)
}

pub fn complete(work: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(work);
}

pub fn refresh_rate(_window: &Window) -> Option<u32> {
    None
}

pub fn refresh_interval(_window: &Window) -> Duration {
    Duration::ZERO
}

#[derive(Default)]
pub struct FullscreenSwitch {
    asked: bool,
    entered: bool,
}

impl FullscreenSwitch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn follow(&mut self, window: &Window, wanted: &mut bool) {
        let shown = window.fullscreen().is_some();
        if *wanted != self.asked {
            window.set_fullscreen(wanted.then_some(Fullscreen::Borderless(None)));
            *self = Self { asked: *wanted, entered: false };
        } else if self.entered && !shown {
            *self = Self::default();
            *wanted = false;
        } else {
            self.entered |= shown;
        }
    }
}

pub fn rehearse_loss(_settings: &Settings, _device: &wgpu::Device) {}

pub fn quit(event_loop: &ActiveEventLoop) {
    event_loop.exit();
    if let Some(window) = web_sys::window() {
        let _ = window.location().reload();
    }
}

fn settings() -> Settings {
    let page = web_sys::window();
    let search = page.as_ref().and_then(|window| window.location().search().ok()).unwrap_or_default();
    let query = UrlSearchParams::new_with_str(&search).ok();
    let given = |name: &str| query.as_ref().and_then(|query| query.get(name)).filter(|value| !value.is_empty());
    let asked = |name: &str| query.as_ref().is_some_and(|query| query.has(name));
    let site = page.and_then(|window| window.document()).and_then(|document| document.body()).and_then(|body| body.dataset().get(GAMEDATA));
    let login = asked("login");
    Settings {
        hotel: given("hotel"),
        variables: given("var").into_iter().collect(),
        gamedata: given(GAMEDATA).or(site).unwrap_or_default(),
        client_assets: given("client-assets").unwrap_or_else(|| DEFAULT_CLIENT_ASSETS.into()),
        demo: !login,
        ask_ticket: login,
        stats: asked("stats"),
        cache_dir: (!asked("no-cache")).then(|| PathBuf::from(STORAGE)),
        ..Settings::default()
    }
}

pub fn run() {
    let settings = settings();
    let mut engine = Engine::new(settings.clone(), modules::register);
    engine.state.options.display.fullscreen = false;
    engine.start();
    match EventLoop::new() {
        Ok(event_loop) => {
            event_loop.set_control_flow(ControlFlow::Wait);
            event_loop.spawn_app(App::new(engine, settings));
        }
        Err(e) => failed(Failure::Graphics, &format!("event loop: {e}")),
    }
}
