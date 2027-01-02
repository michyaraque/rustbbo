#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use client::engine::Engine;
use client::engine::keybinds;
use client::engine::options::GraphicsApi;
use client::host::{Event, Exit, News, Settings, Stage};
use client::modules;
use client::modules::client_login::{FINGERPRINT_VARIABLE, HOTEL_ARGUMENT, TICKET_VARIABLE, deeplink};
use client::modules::client_plugins::{self, manager::handed};
use client::shell::{self, Entrance};
use render::{Magnification, Redraw};
use ui::edit::{Key as EditKey, Modifiers as EditModifiers};
use ui::skin::Rect;

#[derive(Clone)]
enum Step {
    Click(f32, f32),
    DoubleClick(f32, f32),
    RightClick(f32, f32),
    Wheel(f32, f32),
    Press(f32, f32),
    Move(f32, f32),
    Release(f32, f32),
    Type(String),
    Key(EditKey, EditModifiers),
    Tab { backward: bool },
    Function(u8),
    Enter,
    Escape,
}

fn named_edit_key(name: &str) -> Option<EditKey> {
    Some(match name {
        "left" => EditKey::Left,
        "right" => EditKey::Right,
        "up" => EditKey::Up,
        "down" => EditKey::Down,
        "home" => EditKey::Home,
        "end" => EditKey::End,
        "backspace" => EditKey::Backspace,
        "delete" => EditKey::Delete,
        "a" => EditKey::SelectAll,
        "c" => EditKey::Copy,
        "x" => EditKey::Cut,
        _ => return None,
    })
}

fn script_key(arg: &str) -> Option<Step> {
    let lower = arg.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('+').collect();
    let name = parts.pop()?;
    if name == "enter" {
        return Some(Step::Enter);
    }
    if name == "esc" || name == "escape" {
        return Some(Step::Escape);
    }
    if name == "tab" {
        return Some(Step::Tab { backward: parts.contains(&"shift") });
    }
    if let Some(number) = name.strip_prefix('f').and_then(|number| number.parse().ok()) {
        return Some(Step::Function(number));
    }
    let mods = EditModifiers { shift: parts.contains(&"shift"), ctrl: parts.contains(&"ctrl") };
    named_edit_key(name).map(|key| Step::Key(key, mods))
}

fn point(arg: Option<String>) -> Option<(f32, f32)> {
    let arg = arg?;
    let (x, y) = arg.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

struct Options {
    settings: Settings,
    snapshot: Option<PathBuf>,
    is_cropped: bool,
    redraw: Redraw,
    seconds: f32,
    after: Option<f32>,
    size: (u32, u32),
    scale: Magnification,
    walk: Option<(i32, i32)>,
    hover: Option<(i32, i32)>,
    select: Option<client::engine::pick::Target>,
    say: Option<String>,
    link: Option<String>,
    deeplink: Option<String>,
    open: Option<client::host::ToolbarIcon>,
    room_level: Option<i32>,
    steps: Vec<Step>,
}

const SNAPSHOT_SIZE: (u32, u32) = (1100, 720);
const CLICK_INTERVAL: f32 = 0.6;
const OF_THE_SYSTEM: &str = "-psn_";

fn options() -> Result<Options, String> {
    let mut settings = Settings {
        gamedata: String::new(),
        client_assets: client::content::DEFAULT_CLIENT_ASSETS.into(),
        cache_dir: std::env::var_os("OC_CACHE").map(PathBuf::from).or_else(|| Some(client::shell::folders::cache())),
        plugins_dir: Some(client::shell::folders::plugins()),
        ticket: std::env::var(TICKET_VARIABLE).ok(),
        fingerprint: std::env::var(FINGERPRINT_VARIABLE).ok(),
        ..Default::default()
    };
    let mut o = Options {
        settings: Settings::default(),
        snapshot: None,
        is_cropped: false,
        redraw: Redraw::Everything,
        seconds: 6.0,
        after: None,
        size: SNAPSHOT_SIZE,
        scale: Magnification::default(),
        walk: None,
        hover: None,
        select: None,
        say: None,
        link: None,
        deeplink: None,
        open: None,
        room_level: None,
        steps: Vec::new(),
    };
    let mut tells_news = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ticket" => settings.ticket = args.next(),
            "--folder" => {
                if let Some(Err(e)) = args.next().map(std::env::set_current_dir) {
                    log::warn!("could not work in the given folder: {e}");
                }
            }
            deeplink::ARGUMENT => {
                o.deeplink = args.next();
                break;
            }
            HOTEL_ARGUMENT => settings.hotel = args.next(),
            "--fingerprint" => settings.fingerprint = args.next(),
            "--var" => settings.variables.extend(args.next()),
            "--gamedata" => settings.gamedata = args.next().unwrap_or_default(),
            "--client-assets" => settings.client_assets = args.next().unwrap_or_default(),
            "--backend" => {
                settings.backend = args.next().and_then(|name| GraphicsApi::named(&name));
                if settings.backend.is_none() {
                    log::warn!("--backend takes auto, vulkan, gl, dx12 or metal");
                }
            }
            "--demo" => settings.demo = true,
            "--news" => tells_news = true,
            "--without-interface" => settings.stage = Stage::WithoutInterface,
            "--login" => settings.ask_ticket = true,
            "--no-cache" => settings.cache_dir = None,
            "--plugins" => {
                settings.plugins_dir = args.next().map(PathBuf::from);
                settings.writes_plugins = true;
            }
            "--show-window" => settings.shown_view = args.next(),
            "--show-tab" => settings.shown_tabs.extend(args.next()),
            "--crop-window" => o.is_cropped = true,
            "--follow-terminal" => settings.follows_terminal = true,
            "--stats" => settings.stats = true,
            "--rhythm" => settings.rhythm = true,
            "--snapshot" => o.snapshot = args.next().map(PathBuf::from),
            "--only-changes" => o.redraw = Redraw::OnlyChanges,
            "--seconds" => o.seconds = args.next().and_then(|s| s.parse().ok()).unwrap_or(6.0),
            "--after" => o.after = args.next().and_then(|s| s.parse().ok()),
            "--size" => o.size = point(args.next()).map_or(SNAPSHOT_SIZE, |(w, h)| (w as u32, h as u32)),
            "--scale" => o.scale = args.next().and_then(|s| s.parse().ok()).map_or(o.scale, Magnification::percent),
            "--walk" => o.walk = args.next().and_then(|s| s.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))),
            "--hover" => o.hover = args.next().and_then(|s| s.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))),
            "--click" => {
                if let Some((x, y)) = args.next().as_deref().and_then(|s| s.split_once(',')) {
                    o.steps.push(Step::Click(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
                }
            }
            "--double-click" => o.steps.extend(point(args.next()).map(|(x, y)| Step::DoubleClick(x, y))),
            "--right-click" => o.steps.extend(point(args.next()).map(|(x, y)| Step::RightClick(x, y))),
            "--wheel" => o.steps.extend(point(args.next()).map(|(x, y)| Step::Wheel(x, y))),
            "--type" => o.steps.extend(args.next().map(Step::Type)),
            "--key" => o.steps.extend(args.next().as_deref().and_then(script_key)),
            "--press" => o.steps.extend(point(args.next()).map(|(x, y)| Step::Press(x, y))),
            "--move" => o.steps.extend(point(args.next()).map(|(x, y)| Step::Move(x, y))),
            "--release" => o.steps.extend(point(args.next()).map(|(x, y)| Step::Release(x, y))),
            "--open" => o.open = args.next().and_then(|s| client::host::ToolbarIcon::from_region(&s.to_uppercase())),
            "--select" => {
                o.select = args.next().and_then(|s| {
                    let (kind, id) = s.split_once(':')?;
                    let id = id.parse().ok()?;
                    match kind {
                        "unit" => Some(client::engine::pick::Target::Unit(id)),
                        "furni" => Some(client::engine::pick::Target::Furni(id)),
                        "wall" => Some(client::engine::pick::Target::WallItem(id)),
                        _ => None,
                    }
                })
            }
            "--say" => o.say = args.next(),
            "--link" => o.link = args.next(),
            "--room-level" => o.room_level = args.next().and_then(|s| s.parse().ok()),
            "--stop-at-trouble" => settings.stops_at_trouble = true,
            other if handed::is_plugin(Path::new(other)) => settings.handed_plugin = Some(other.into()),
            other if other.starts_with(OF_THE_SYSTEM) => {}
            other => return Err(format!("{other} is not known: --help says what there is")),
        }
    }
    settings.news = if settings.demo && !tells_news { News::Kept } else { News::Told };
    o.settings = settings;
    Ok(o)
}

fn cropped(rgba: &[u8], (width, height): (u32, u32), window: Rect) -> (Vec<u8>, (u32, u32)) {
    let clamp = |at: i32, most: u32| at.clamp(0, most as i32) as usize;
    let (left, right) = (clamp(window.x, width), clamp(window.x + window.w, width));
    let (top, bottom) = (clamp(window.y, height), clamp(window.y + window.h, height));
    let rows = rgba.chunks_exact(width as usize * 4).take(bottom).skip(top);
    (rows.flat_map(|row| &row[left * 4..right * 4]).copied().collect(), ((right - left) as u32, (bottom - top) as u32))
}

fn snapshot(o: Options) -> ExitCode {
    let path = o.snapshot.clone().expect("snapshot path");
    let mut renderer = match o.settings.backend {
        Some(api) => render::headless_on(api.backends(), None),
        None => render::headless(),
    }
    .expect("no gpu adapter");
    renderer.redraw_only(o.redraw);
    let mut engine = Engine::new(o.settings.clone(), modules::register);
    engine.forget_options();
    engine.state.screen.native_zoom = o.scale;
    engine.start();
    let size = o.size;
    let step = 1.0 / 60.0;
    let start = Instant::now();
    let mut acted = false;
    let mut simulated = 0.0;
    let mut steps = o.steps.clone().into_iter();
    let mut next_click = f32::MAX;
    let mut end = o.seconds;
    while simulated < end {
        engine.frame(&mut renderer, size, step);
        simulated += step;
        match engine.state.exit.take() {
            Some(Exit::Quit) => break,
            Some(Exit::Failed) => {
                engine.shutdown();
                return ExitCode::FAILURE;
            }
            Some(exit @ (Exit::Login | Exit::SwitchAvatar)) => {
                let entrance = if exit == Exit::Login { Entrance::AskForTicket } else { Entrance::WithItsTicket };
                shell::relaunch(&mut engine, &o.settings, entrance);
                renderer = renderer.emptied();
                acted = false;
            }
            None => {}
        }
        if simulated >= next_click {
            next_click = simulated + CLICK_INTERVAL;
            match steps.next() {
                Some(Step::Click(x, y)) => {
                    engine.blur(x, y);
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    engine.emit(Event::Press { x, y });
                    engine.emit(Event::Click { x, y });
                    engine.emit(Event::Release { x, y });
                }
                Some(Step::DoubleClick(x, y)) => {
                    engine.blur(x, y);
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    engine.emit(Event::Press { x, y });
                    engine.emit(Event::Click { x, y });
                    engine.emit(Event::Release { x, y });
                    engine.emit(Event::Press { x, y });
                    engine.emit(Event::Click { x, y });
                    engine.emit(Event::DoubleClick { x, y });
                    engine.emit(Event::Release { x, y });
                }
                Some(Step::RightClick(x, y)) => {
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    engine.emit(Event::RightClick { x, y });
                }
                Some(Step::Wheel(x, y)) => {
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    engine.emit(Event::Wheel { steps: 1, x, y });
                }
                Some(Step::Press(x, y)) => {
                    engine.blur(x, y);
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    engine.emit(Event::Press { x, y });
                }
                Some(Step::Move(x, y)) => {
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                }
                Some(Step::Release(x, y)) => {
                    engine.state.ui.mouse = (x as i32, y as i32);
                    engine.emit(Event::Hover { x, y });
                    if engine.state.ui.completes_click(x as i32, y as i32) {
                        engine.emit(Event::Click { x, y });
                    }
                    engine.emit(Event::Release { x, y });
                }
                Some(Step::Type(text)) => {
                    engine.state.type_text(&text);
                }
                Some(Step::Enter) => engine.perform(keybinds::Action::Submit),
                Some(Step::Escape) => engine.perform(keybinds::Action::Cancel),
                Some(Step::Tab { backward }) => engine.tab(backward),
                Some(Step::Function(number)) => {
                    let (key, mods) = (keybinds::Key::Function(number), keybinds::Mods::default());
                    if !engine.offers_key(key, mods, keybinds::Press::First)
                        && let Some(action) = engine.key(key, mods)
                    {
                        engine.perform(action);
                    }
                }
                Some(Step::Key(key, mods)) => {
                    if let Some(copied) = engine.state.edit(key, mods).clipboard {
                        log::info!("copied {} chars", copied.chars().count());
                    }
                }
                None => {
                    next_click = f32::MAX;
                    end = o.after.map_or(end, |after| simulated + after);
                }
            }
        }
        let sessionless = (!engine.state.settings.demo || engine.state.settings.ask_ticket) && engine.state.settings.ticket.is_none();
        let state = &engine.state;
        let in_hotel_view = state.room.is_none() && state.boot.is_some() && !state.loading.visible;
        let ready = sessionless || in_hotel_view || state.room.as_ref().is_some_and(|r| r.is_ready());
        if !acted && ready && simulated > o.seconds / 3.0 {
            acted = true;
            if let Some((x, y)) = o.walk {
                engine.emit(Event::TileClicked { x, y });
            }
            if let Some((x, y)) = o.hover
                && let Some(view) = engine.state.room.as_ref()
                && let Some((sx, sy, _)) = view.screen(glam::DVec3::new(x as f64, y as f64, view.floor_z(x, y)))
            {
                let c = engine.state.screen.center();
                let (x, y) = (sx as f32 + c[0], sy as f32 + c[1]);
                engine.state.ui.mouse = (x as i32, y as i32);
                engine.emit(Event::Hover { x, y });
            }
            if o.select.is_some() {
                let target = o.select;
                engine.state.selected = target;
                engine.emit(Event::Selected(target));
            }
            if let Some(text) = o.say.clone() {
                engine.emit(Event::Text { line: text, shift: false });
            }
            if let Some(level) = o.room_level {
                engine.emit(Event::Zoom { level });
            }
            if let Some(icon) = o.open {
                engine.emit(Event::Toolbar(icon));
            }
            if let Some(link) = o.link.clone() {
                engine.emit(Event::ClientLink(link));
            }
            next_click = simulated + CLICK_INTERVAL;
        }
        std::thread::sleep(Duration::from_secs_f32(step));
    }
    if let Some(tab) = engine.state.settings.shown_tabs.front().filter(|_| engine.state.settings.stops_at_trouble) {
        log::error!("the tab \"{tab}\" is not open: no window of a plugin was there");
        engine.shutdown();
        return ExitCode::FAILURE;
    }
    let rgba = renderer.render_to_rgba(size, engine.state.screen.zoom, &engine.list);
    let window = engine.state.ui.roll.find(client_plugins::WINDOW).and_then(|window| engine.state.ui.rect_of(window));
    let (rgba, size) = match window.filter(|_| o.is_cropped) {
        Some(window) => cropped(&rgba, size, window),
        None => (rgba, size),
    };
    let file = std::fs::File::create(&path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(&rgba)).expect("write png");
    let (ready, total) = engine.state.assets.stats();
    log::info!(
        "snapshot {} after {:.1}s: {} quads, {} draw calls, libraries {ready}/{total}, atlas {} KiB in {} pages",
        path.display(),
        start.elapsed().as_secs_f32(),
        engine.list.quads.len(),
        renderer.last_draw_calls(),
        renderer.atlas.used_bytes() / 1024,
        renderer.atlas.page_count()
    );
    engine.shutdown();
    ExitCode::SUCCESS
}

fn print(text: &str) {
    platform::console::join();
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn main() -> ExitCode {
    let named = format!("{} {}", shell::PRODUCT, env!("CARGO_PKG_VERSION"));
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            print(&named);
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h" | "/?") => {
            print(&format!("{named}\n\n{}", shell::help::HELP));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu_core=warn,wgpu_hal=warn,naga=warn")).init();
    let mut o = match options() {
        Ok(options) => options,
        Err(why) => {
            print(&why);
            return ExitCode::FAILURE;
        }
    };
    if let Some(link) = o.deeplink.take() {
        if deeplink::hand_over(&link) {
            return ExitCode::SUCCESS;
        }
        o.settings.ticket = deeplink::ticket(&link);
    }
    if let Some(dir) = &o.settings.cache_dir {
        let _ = std::fs::create_dir_all(dir);
    }
    if o.snapshot.is_some() {
        return snapshot(o);
    }
    let _watch = shell::crashes::watch(shell::folders::crashes(), o.settings.cache_dir.as_deref(), shell::STALLS);
    let mut engine = Engine::new(o.settings.clone(), modules::register);
    engine.start();
    shell::run(engine, o.settings);
    ExitCode::SUCCESS
}
