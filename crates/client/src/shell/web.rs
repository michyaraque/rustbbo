use std::cell::Cell;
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
const TICKET: &str = "ticket";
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
    let dataset = page
        .as_ref()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
        .map(|body| body.dataset());
    let query = UrlSearchParams::new_with_str(&search).ok();
    let given = |name: &str| query.as_ref().and_then(|query| query.get(name)).filter(|value| !value.is_empty());
    let asked = |name: &str| query.as_ref().is_some_and(|query| query.has(name));
    let site = |name: &str| dataset.as_ref().and_then(|data| data.get(name)).filter(|value| !value.is_empty());
    let variables = query
        .as_ref()
        .map(|query| {
            query
                .get_all("var")
                .iter()
                .filter_map(|value| value.as_string())
                .filter(|value| !value.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let ticket = given(TICKET).or_else(|| site(TICKET));
    let login = asked("login");
    let demo = !login && ticket.is_none();
    let ask_ticket = login && ticket.is_none();
    let stats_top = given("stats-top")
        .or_else(|| site("statsTop"))
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(0.0);
    Settings {
        ticket,
        hotel: given("hotel"),
        fingerprint: given("fingerprint").or_else(|| site("fingerprint")),
        variables,
        gamedata: given(GAMEDATA).or_else(|| site(GAMEDATA)).unwrap_or_default(),
        client_assets: given("client-assets").unwrap_or_else(|| DEFAULT_CLIENT_ASSETS.into()),
        demo,
        ask_ticket,
        stats: asked("stats"),
        stats_top,
        cache_dir: (!asked("no-cache")).then(|| PathBuf::from(STORAGE)),
        ..Settings::default()
    }
}

thread_local! {
    static PENDING_STATS: Cell<Option<bool>> = const { Cell::new(None) };
}

pub fn set_stats(show: bool) {
    PENDING_STATS.with(|cell| cell.set(Some(show)));
}

pub fn take_stats_override() -> Option<bool> {
    PENDING_STATS.with(Cell::take)
}

fn stats_override() -> Option<bool> {
    let raw = web_sys::window()?.document()?.body()?.dataset().get("stats")?;
    match raw.as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

pub fn run() {
    let settings = settings();
    let mut engine = Engine::new(settings.clone(), modules::register);
    engine.state.options.display.fullscreen = false;
    if let Some(show) = stats_override() {
        engine.state.options.display.performance = show;
    }
    engine.start();
    match EventLoop::new() {
        Ok(event_loop) => {
            event_loop.set_control_flow(ControlFlow::Wait);
            event_loop.spawn_app(App::new(engine, settings));
        }
        Err(e) => failed(Failure::Graphics, &format!("event loop: {e}")),
    }
}
