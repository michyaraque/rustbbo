use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use platform::clipboard::Clipboard;
use platform::clock::Instant;
use platform::notice::{Failure, failed};
use platform::standing::Standing;
use platform::watchdog::{Journal, Watchdog};
use render::Magnification;
use ui::edit::Modifiers as EditModifiers;
use ui::window::Pointer;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, OwnedDisplayHandle};
use winit::window::{CursorIcon, Window, WindowId};

use super::alt_code::AltCode;
use super::attempts::Attempts;
use super::gpu::{Gpu, Opening, Proof, TICK, present_mode};
use super::keys::{chord_key, edit_key, key_code};
use super::recovery::{REOPEN_AFTER, Remedy, SurfaceHealth, Trouble};
use super::reopening::{Outage, Reopening};
use super::rhythm::{Picture, Posture, Rhythm, Stage, Turn};
use super::stages::Accepts;
#[cfg(all(unix, not(target_os = "macos")))]
use super::windowing::{self, Windowing};
use super::{Pacing, STALLS, host, window_title};
use crate::engine::Engine;
use crate::engine::input::{Clicks, PointerInput, Pressed};
use crate::engine::keybinds;
use crate::engine::options::{BackgroundRate, Display, FrameLimit, GraphicsApi, Switch};
use crate::engine::pace::{Pace, beat};
use crate::host::{Event, Exit, Modifiers, Phase, Settings};
use crate::modules;

const ACCENTS_NEED_IME: bool = cfg!(target_os = "macos");
const EARLY: Duration = Duration::from_millis(1);
const RHYTHM: &str = "rhythm.log";
const NOTED_ERRORS: u32 = 20;
const PATIENCE: Duration = Duration::from_secs(1);
const OVERLAY_BEAT: Duration = Duration::from_millis(33);
const SOFTWARE_RATE: u32 = 30;
const LONG_ABSENCE: Duration = Duration::from_secs(60);
const SERVER_PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrance {
    AskForTicket,
    WithItsTicket,
}

pub fn relaunch(engine: &mut Engine, settings: &Settings, entrance: Entrance) {
    let mut settings = settings.clone();
    settings.ask_ticket = entrance == Entrance::AskForTicket;
    settings.ticket = engine.state.settings.ticket.take().filter(|_| entrance == Entrance::WithItsTicket);
    if entrance == Entrance::WithItsTicket {
        settings.hotel = engine.state.net.hotel.clone().or(settings.hotel);
    }
    let screen = engine.state.screen;
    let options = engine.state.options.clone();
    let updates = std::mem::take(&mut engine.state.updates);
    let adapter = std::mem::take(&mut engine.state.stats.adapter);
    engine.shutdown();
    let mut next = Engine::new(settings, modules::register);
    next.state.screen.native_zoom = screen.native_zoom;
    next.state.screen.focused = screen.focused;
    next.state.screen.monitor = screen.monitor;
    next.state.screen.refresh_hz = screen.refresh_hz;
    next.state.options = options;
    next.state.updates = updates;
    next.state.stats.adapter = adapter;
    next.start();
    *engine = next;
}

fn monitor_size(window: &Window) -> Option<(u32, u32)> {
    window.current_monitor().map(|m| m.size()).filter(|s| s.width > 0 && s.height > 0).map(|s| (s.width, s.height))
}

fn native_zoom(scale_factor: f64) -> Magnification {
    Magnification::percent((scale_factor * 100.0).round() as u32)
}

fn remembered(engine: &mut Engine, settings: &Settings, journal: &Journal) -> Attempts {
    let (dir, now) = (settings.cache_dir.as_deref(), platform::clock::unix_millis());
    if settings.backend.is_some() {
        return Attempts::trusting(dir, now);
    }
    let attempts = Attempts::load(dir, now);
    if let Some(broken) = attempts.broken() {
        journal.note(&format!("the last start did not show a picture with {broken}, another way is tried first"));
    }
    let chosen = &mut engine.state.options.display.api;
    if *chosen != GraphicsApi::Automatic && attempts.broke(chosen.tag()) {
        *chosen = GraphicsApi::Automatic;
    }
    attempts
}

fn wanted_display(engine: &Engine, settings: &Settings) -> Display {
    let display = engine.state.display();
    Display { api: settings.backend.unwrap_or(display.api), ..display }
}

enum Shown {
    Presented,
    Unchanged,
    Retry,
    Occluded,
}

pub struct App {
    engine: Engine,
    settings: Settings,
    title: (Option<String>, Option<String>),
    gpu: Option<Gpu>,
    opening: Option<Receiver<(Attempts, Result<Gpu, String>)>>,
    attempts: Attempts,
    screen: Option<OwnedDisplayHandle>,
    reopening: Option<Reopening>,
    outage: Option<Outage>,
    clipboard: Clipboard,
    fullscreen: host::FullscreenSwitch,
    last: Instant,
    due: Instant,
    cursor: (f32, f32),
    pointer: PointerInput,
    on_screen: (f32, f32),
    clicks: Clicks,
    ctrl: bool,
    shortcut: bool,
    cursor_icon: CursorIcon,
    cursor_hidden: bool,
    composes: bool,
    presented: Instant,
    minimized: bool,
    occluded: bool,
    health: SurfaceHealth,
    journal: Journal,
    alt_code: AltCode,
    rhythm: Rhythm,
    standing: Option<Standing>,
    left: Option<Instant>,
    server_silent: bool,
    refused_pages: Option<u32>,
}

impl App {
    pub fn new(mut engine: Engine, settings: Settings) -> Self {
        let journal = Journal::open(settings.cache_dir.as_deref(), STALLS);
        let recorded = settings.rhythm.then(|| Journal::open(settings.cache_dir.as_deref(), RHYTHM));
        let attempts = remembered(&mut engine, &settings, &journal);
        Self {
            health: SurfaceHealth::default(),
            rhythm: Rhythm::new(Watchdog::start(journal.clone(), &Stage::NAMES, PATIENCE), recorded),
            journal,
            alt_code: AltCode::default(),
            standing: None,
            left: None,
            server_silent: false,
            refused_pages: None,
            engine,
            settings,
            title: (None, None),
            gpu: None,
            opening: None,
            attempts,
            screen: None,
            reopening: None,
            outage: None,
            clipboard: Clipboard::default(),
            fullscreen: host::FullscreenSwitch::new(),
            last: Instant::now(),
            due: Instant::now(),
            cursor: (0.0, 0.0),
            pointer: PointerInput::default(),
            on_screen: (0.0, 0.0),
            clicks: Clicks::default(),
            ctrl: false,
            shortcut: false,
            cursor_icon: CursorIcon::Default,
            cursor_hidden: false,
            composes: false,
            presented: Instant::now(),
            minimized: false,
            occluded: false,
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn windowing(&mut self) -> Windowing {
        windowing::choose(wanted_display(&self.engine, &self.settings).api, &mut self.attempts)
    }

    fn adopt_gpu(&mut self) {
        let Some((attempts, opened)) = self.opening.as_ref().and_then(|opening| opening.try_recv().ok()) else { return };
        self.opening = None;
        self.attempts = attempts;
        match opened {
            Ok(gpu) => {
                #[cfg(windows)]
                host::set_window_icons(&gpu.window, gpu.window.scale_factor());
                #[cfg(not(windows))]
                gpu.window.set_window_icon(host::app_icon());
                self.install(gpu);
            }
            Err(reason) => failed(Failure::Graphics, &reason),
        }
    }

    fn install(&mut self, mut gpu: Gpu) {
        gpu.fit_window();
        let screen = &mut self.engine.state.screen;
        let journal = self.journal.clone();
        gpu.renderer.on_loss(move |reason, message| journal.note(&format!("graphics device lost: {reason:?} {message}")));
        let (journal, noted) = (self.journal.clone(), AtomicU32::new(0));
        gpu.renderer.device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            if noted.fetch_add(1, Ordering::Relaxed) < NOTED_ERRORS {
                journal.note(&format!("graphics error: {error}"));
            }
        }));
        screen.native_zoom = native_zoom(gpu.window.scale_factor());
        screen.monitor = monitor_size(&gpu.window);
        screen.refresh_hz = host::refresh_rate(&gpu.window);
        self.engine.state.stats.adapter = Some(gpu.adapter.clone());
        host::rehearse_loss(&self.settings, &gpu.renderer.device);
        gpu.window.request_redraw();
        self.gpu = Some(gpu);
    }

    fn follow_reopening(&mut self) {
        let Some((reopening, gpu)) = self.reopening.as_ref().zip(self.gpu.as_ref()) else { return };
        let Some(opened) = reopening.poll(&gpu.window) else { return };
        self.reopening = None;
        let now = Instant::now();
        match opened {
            Ok(gpu) => self.replace(gpu),
            Err(reason) => {
                self.health.reopen_later(now);
                if self.outage.get_or_insert_with(|| Outage::new(now)).refuse(&reason) {
                    self.journal.note(&format!("no new graphics device ({reason}), trying again every {} s", REOPEN_AFTER.as_secs()));
                }
            }
        }
    }

    fn replace(&mut self, mut gpu: Gpu) {
        self.rhythm.enter(Stage::Reopen);
        if let Some(lost) = self.gpu.take() {
            gpu.succeed(lost);
        }
        self.engine.refill(&mut gpu.renderer);
        self.health.presented();
        self.install(gpu);
        let now = Instant::now();
        let outage = self.outage.get_or_insert_with(|| Outage::new(now));
        outage.reopened(now);
        self.journal.note(&format!("a new graphics device is open after {} ms, its images come back", outage.millis(now)));
        self.rhythm.enter(Stage::Events);
    }

    fn reopen(&mut self, now: Instant) {
        let Some(gpu) = self.gpu.as_ref() else { return };
        let outage = self.outage.get_or_insert_with(|| Outage::new(now));
        let accepts = if gpu.adapter.is_software() { Accepts::Anything } else { outage.accepts(now) };
        let Some(screen) = self.screen.clone() else { return };
        let display = wanted_display(&self.engine, &self.settings);
        self.reopening = Some(Reopening::begin(gpu.window.clone(), screen, display, accepts));
    }

    fn note_recovery(&mut self) {
        if let Some(outage) = self.outage.take() {
            self.journal.note(&format!("the picture is back {} ms after the graphics device was lost", outage.millis(Instant::now())));
        }
    }

    fn paste(&mut self) {
        if let Some(pasted) = self.clipboard.take() {
            self.engine.state.type_text(&pasted);
        }
    }

    fn finish(&mut self, event_loop: &ActiveEventLoop) -> bool {
        if let Some(copied) = self.engine.state.clipboard.take() {
            self.clipboard.write(copied);
        }
        self.paste();
        if std::mem::take(&mut self.engine.state.raise_window)
            && let Some(gpu) = self.gpu.as_ref()
        {
            gpu.window.set_minimized(false);
            gpu.window.focus_window();
        }
        match self.engine.state.exit.take() {
            None => false,
            Some(Exit::Quit | Exit::Failed) => {
                self.engine.leave();
                self.attempts.end();
                host::quit(event_loop);
                true
            }
            Some(Exit::Login) => {
                if platform::RUNS_IN_A_PAGE && !self.settings.ask_ticket {
                    self.engine.leave();
                    self.attempts.end();
                    host::quit(event_loop);
                    return true;
                }
                self.relogin(Entrance::AskForTicket);
                false
            }
            Some(Exit::SwitchAvatar) => {
                self.relogin(Entrance::WithItsTicket);
                false
            }
        }
    }

    fn relogin(&mut self, entrance: Entrance) {
        relaunch(&mut self.engine, &self.settings, entrance);
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.renderer = gpu.renderer.emptied();
        }
        self.pointer = Default::default();
        self.due = Instant::now();
    }

    fn tick(&mut self) -> f32 {
        let Some(gpu) = self.gpu.as_mut() else { return 0.0 };
        if let Some(show) = host::take_stats_override() {
            self.engine.state.options.display.performance = show;
            gpu.renderer.invalidate();
        }
        if let Some(path) = platform::handed::next() {
            self.engine.emit(Event::FileDropped(path));
        }
        self.rhythm.enter(Stage::Logic);
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.25);
        self.last = now;
        let size = (gpu.config.width, gpu.config.height);
        self.engine.tick(&mut gpu.renderer, size, dt);
        dt
    }

    fn pace(&self, monitor: Duration) -> (Pace, BackgroundRate) {
        let display = &self.engine.state.display();
        let background = if self.engine.state.screen.focused { BackgroundRate::Unchanged } else { display.background_rate };
        let background = self.engine.state.screen.most_fps.map_or(background, |most| background.at_most(most));
        let is_software = self.gpu.as_ref().is_some_and(|gpu| gpu.adapter.is_software());
        let slowed = (is_software && display.frame_limit == FrameLimit::Monitor).then_some(SOFTWARE_RATE);
        let asked = self.engine.state.screen.frame_rate.or(slowed).map(|fps| Display { frame_limit: FrameLimit::Fps(fps), ..*display });
        (Pace::new(monitor, asked.as_ref().unwrap_or(display), background), background)
    }

    fn next_frame(&mut self, shown: Shown, now: Instant) -> Instant {
        let monitor = self.gpu.as_ref().map_or(TICK, |g| g.interval);
        let (pace, background) = self.pace(monitor);
        let standing = pace.standing(background);
        if self.standing != Some(standing) {
            standing.take();
            self.standing = Some(standing);
        }
        match shown {
            Shown::Presented => pace.next(self.due, now),
            Shown::Retry => now,
            Shown::Unchanged => pace.rest(self.due, now),
            Shown::Occluded => beat(TICK, self.due, now),
        }
    }

    fn background(&mut self) -> Shown {
        self.tick();
        self.engine.modules.account();
        Shown::Occluded
    }

    fn redraw(&mut self) -> Shown {
        let dt = self.tick();
        let Some(gpu) = self.gpu.as_mut() else { return Shown::Retry };
        if gpu.renderer.is_lost() {
            return self.missed(Trouble::Device);
        }
        if self.engine.is_refilling() && self.outage.as_ref().is_some_and(|outage| outage.waits_for_images(Instant::now())) {
            return Shown::Occluded;
        }
        let size = (gpu.config.width, gpu.config.height);
        self.rhythm.enter(Stage::Draw);
        self.engine.draw(&mut gpu.renderer, dt);
        let icon = match self.engine.state.ui.pointer {
            Pointer::Arrow | Pointer::Hidden => CursorIcon::Default,
            Pointer::Hand => CursorIcon::Pointer,
            Pointer::Text | Pointer::Write => CursorIcon::Text,
            Pointer::Help => CursorIcon::Help,
            Pointer::Crosshair => CursorIcon::Crosshair,
            Pointer::Move => CursorIcon::Move,
            Pointer::Grab => CursorIcon::Grab,
            Pointer::Grabbing => CursorIcon::Grabbing,
            Pointer::Wait => CursorIcon::Wait,
            Pointer::NotAllowed => CursorIcon::NotAllowed,
            Pointer::ZoomIn => CursorIcon::ZoomIn,
            Pointer::ZoomOut => CursorIcon::ZoomOut,
        };
        if icon != self.cursor_icon {
            self.cursor_icon = icon;
            gpu.window.set_cursor(icon);
        }
        let is_hidden = self.engine.state.screen.mouse_hidden || self.engine.state.ui.pointer == Pointer::Hidden;
        if is_hidden != self.cursor_hidden {
            self.cursor_hidden = is_hidden;
            gpu.window.set_cursor_visible(!self.cursor_hidden);
        }
        let composes = ACCENTS_NEED_IME && self.engine.state.takes_text();
        if composes != self.composes {
            self.composes = composes;
            gpu.window.set_ime_allowed(composes);
        }
        let state = &self.engine.state;
        let (hotel, name) = (state.net.hotel.as_deref(), state.me.as_ref().map(|m| m.name.as_str()));
        if (hotel, name) != (self.title.0.as_deref(), self.title.1.as_deref()) {
            gpu.window.set_title(&window_title(hotel, name));
            self.title = (hotel.map(str::to_string), name.map(str::to_string));
        }
        let vsync = self.engine.state.is_on(Switch::Vsync);
        let display = &mut self.engine.state.options.display;
        self.fullscreen.follow(&gpu.window, &mut display.fullscreen);
        if gpu.config.present_mode != present_mode(vsync) {
            gpu.config.present_mode = present_mode(vsync);
            gpu.reconfigure();
        }
        if !gpu.is_configured {
            return self.missed(Trouble::Lost);
        }
        let start = Instant::now();
        // The overlays of the graphics cards paint themselves on the frames of a full screen game: without new ones they freeze.
        if display.fullscreen && !gpu.adapter.is_software() && start.duration_since(self.presented) >= OVERLAY_BEAT {
            gpu.renderer.invalidate();
        }
        let changed = gpu.renderer.prepare(size, self.engine.state.screen.zoom, &self.engine.list);
        if !changed {
            self.engine.state.stats.record(Phase::Render, start);
            return Shown::Unchanged;
        }
        let render = start.elapsed();
        self.rhythm.enter(Stage::Acquire);
        let start = Instant::now();
        let acquired = gpu.surface.get_current_texture();
        self.engine.state.stats.record(Phase::Acquire, start);
        let texture = match acquired {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => return self.missed(Trouble::Outdated),
            wgpu::CurrentSurfaceTexture::Lost => return self.missed(Trouble::Lost),
            wgpu::CurrentSurfaceTexture::Occluded => return self.missed(Trouble::Covered),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Validation => return self.missed(Trouble::Stalled),
        };
        self.health.presented();
        self.presented = start;
        self.rhythm.enter(Stage::Present);
        let view = texture.texture.create_view(&Default::default());
        let now = Instant::now();
        let start = now.checked_sub(render).unwrap_or(now);
        gpu.renderer.draw(&view);
        gpu.window.pre_present_notify();
        gpu.renderer.queue.present(texture);
        self.attempts.shown(gpu.backend(), gpu.adapter.hardware);
        self.engine.state.stats.record(Phase::Render, start);
        self.note_recovery();
        Shown::Presented
    }

    fn missed(&mut self, trouble: Trouble) -> Shown {
        let Some(gpu) = self.gpu.as_mut() else { return Shown::Retry };
        gpu.renderer.invalidate();
        let trouble = if gpu.renderer.is_lost() { Trouble::Device } else { trouble };
        if trouble == Trouble::Device && self.reopening.is_some() {
            return Shown::Occluded;
        }
        let now = Instant::now();
        match self.health.remedy(trouble, now) {
            Remedy::Wait => return Shown::Occluded,
            Remedy::Reconfigure => gpu.reconfigure(),
            Remedy::Recreate => gpu.recreate(),
            Remedy::Reopen => {
                self.reopen(now);
                return Shown::Occluded;
            }
        }
        if self.health.is_repeated() || trouble == Trouble::Lost {
            self.journal.note(&format!("the window got no image ({trouble:?}), its surface was renewed"));
        }
        if self.health.is_repeated() { Shown::Occluded } else { Shown::Retry }
    }

    fn takes_alt_code(&self) -> bool {
        let modifiers = &self.engine.state.modifiers;
        cfg!(windows) && modifiers.alt && !modifiers.ctrl
    }

    fn note_silence(&mut self) {
        let silent = self.engine.server_silence().is_some_and(|silence| silence >= SERVER_PATIENCE);
        if std::mem::replace(&mut self.server_silent, silent) != silent {
            self.journal.note(if silent { "nothing arrives from the server" } else { "the server is heard again or the connection is over" });
        }
        for remark in self.engine.state.net.remarks.drain(..) {
            self.journal.note(&remark);
        }
    }

    fn note_refused_pages(&mut self) {
        let refused = self.gpu.as_ref().and_then(|gpu| gpu.renderer.atlas.refused_pages());
        if std::mem::replace(&mut self.refused_pages, refused) != refused
            && let Some(pages) = refused
        {
            self.journal.note(&format!("the graphics card has no memory for {pages} pages of images, the unused ones make room"));
        }
    }

    fn follow_absence(&mut self, focused: bool) {
        if !focused {
            self.left.get_or_insert_with(Instant::now);
        } else if self.left.take().is_some_and(|left| left.elapsed() >= LONG_ABSENCE) {
            platform::program::read_ahead();
        }
    }

    fn posture(&self) -> Posture {
        if self.minimized {
            Posture::Minimized
        } else if self.occluded {
            Posture::Hidden
        } else if self.engine.state.screen.focused {
            Posture::Front
        } else {
            Posture::Back
        }
    }

    fn slowest_module(&self) -> Option<(&'static str, f32)> {
        self.engine.modules.last_costs().map(|(name, cost)| (name, cost.total())).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn record_turn(&mut self, shown: &Shown) {
        if self.rhythm.is_recorded() {
            let picture = if matches!(shown, Shown::Presented) { Picture::New } else { Picture::Same };
            self.rhythm.turn(Turn { posture: self.posture(), picture, module: self.slowest_module(), phases: self.engine.state.stats.last_phases });
        }
    }

    fn note_slow_frame(&self, begun: Instant) {
        let spent = begun.elapsed();
        if spent < PATIENCE {
            return;
        }
        let slowest = self.engine.modules.last_costs().max_by(|a, b| a.1.total().total_cmp(&b.1.total()));
        let phases = &self.engine.state.stats.last_phases;
        let focused = self.engine.state.screen.focused;
        self.journal.note(&format!("a frame took {} ms (focused {focused}): phases {phases:.0?}, slowest module {slowest:?}", spent.as_millis()));
    }
}

impl ApplicationHandler for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {
        self.rhythm.enter(Stage::Events);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.adopt_gpu();
        self.follow_reopening();
        let Some(gpu) = self.gpu.as_ref() else {
            return event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
        };
        let hidden = self.minimized || self.occluded;
        if host::PACING == Pacing::Display && !hidden {
            gpu.window.request_redraw();
            return event_loop.set_control_flow(ControlFlow::Wait);
        }
        let now = Instant::now();
        if now >= self.due {
            let shown = if hidden { self.background() } else { self.redraw() };
            self.note_slow_frame(now);
            self.rhythm.enter(Stage::Events);
            self.note_silence();
            self.note_refused_pages();
            let left = self.finish(event_loop);
            self.record_turn(&shown);
            if left {
                return;
            }
            self.due = self.next_frame(shown, now);
        }
        self.rhythm.enter(Stage::Waiting);
        event_loop.set_control_flow(if self.due > Instant::now() { ControlFlow::WaitUntil(self.due) } else { ControlFlow::Poll });
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() || self.opening.is_some() {
            return;
        }
        let window = Arc::new(event_loop.create_window(host::window_attributes(event_loop)).expect("create window"));
        let screen = event_loop.owned_display_handle();
        self.screen = Some(screen.clone());
        let mut attempts = std::mem::take(&mut self.attempts);
        let display = wanted_display(&self.engine, &self.settings);
        let (sender, opening) = channel();
        self.opening = Some(opening);
        host::complete(async move {
            let opening = Opening {
                window: window.clone(),
                screen,
                display,
                attempts: &mut attempts,
                accepts: Accepts::Anything,
                proof: if platform::RUNS_IN_A_PAGE { Proof::Device } else { Proof::Picture },
            };
            let surface = async |instance: &wgpu::Instance| instance.create_surface(window.clone()).map_err(|e| e.to_string());
            let opened = opening.run(surface).await;
            let _ = sender.send((attempts, opened));
        });
        self.adopt_gpu();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let is_played = matches!(event, WindowEvent::MouseInput { .. } | WindowEvent::KeyboardInput { .. });
        self.received(event_loop, event);
        if is_played {
            self.engine.send_at_once();
        }
    }
}

impl App {
    fn received(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.engine.leave();
                self.attempts.end();
                event_loop.exit();
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                if let Some(gpu) = self.gpu.as_mut().filter(|_| !occluded) {
                    gpu.renderer.invalidate();
                }
            }
            WindowEvent::DroppedFile(path) => self.engine.emit(Event::FileDropped(path)),
            WindowEvent::Focused(focused) => {
                self.engine.state.screen.focused = focused;
                self.follow_absence(focused);
            }
            WindowEvent::Resized(size) => {
                self.minimized = size.width == 0 || size.height == 0;
                if let Some(gpu) = self.gpu.as_mut().filter(|_| !self.minimized) {
                    gpu.resize(size.width, size.height);
                    gpu.interval = host::refresh_interval(&gpu.window);
                    self.engine.state.screen.monitor = monitor_size(&gpu.window);
                    self.engine.state.screen.refresh_hz = host::refresh_rate(&gpu.window);
                }
            }
            WindowEvent::Moved(_) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.interval = host::refresh_interval(&gpu.window);
                    self.engine.state.screen.monitor = monitor_size(&gpu.window);
                    self.engine.state.screen.refresh_hz = host::refresh_rate(&gpu.window);
                }
            }
            WindowEvent::RedrawRequested if self.minimized || self.occluded => {}
            WindowEvent::RedrawRequested if host::PACING == Pacing::Display => {
                let now = Instant::now();
                if self.gpu.is_some() && now + EARLY >= self.due {
                    let shown = self.redraw();
                    if !self.finish(event_loop) {
                        self.due = self.next_frame(shown, now);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.renderer.invalidate();
                }
                self.redraw();
                self.finish(event_loop);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y.signum() as i32,
                    MouseScrollDelta::PixelDelta(p) => p.y.signum() as i32,
                };
                if steps != 0 {
                    self.engine.emit(Event::Wheel { steps, x: self.cursor.0, y: self.cursor.1 });
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                let state = m.state();
                self.ctrl = state.control_key();
                self.shortcut = if cfg!(target_os = "macos") { state.super_key() } else { state.control_key() && !state.alt_key() };
                self.engine.state.modifiers = Modifiers { ctrl: state.control_key(), shift: state.shift_key(), alt: state.alt_key() };
                if !state.alt_key()
                    && let Some(typed) = self.alt_code.release()
                {
                    self.engine.state.type_text(typed.encode_utf8(&mut [0; 4]));
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.engine.state.screen.native_zoom = native_zoom(scale_factor);
                #[cfg(windows)]
                if let Some(gpu) = &self.gpu {
                    host::set_window_icons(&gpu.window, scale_factor);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.gpu.as_ref().map_or(1.0, |gpu| gpu.window.scale_factor());
                self.on_screen = ((position.x / scale).floor() as f32, (position.y / scale).floor() as f32);
                let p = self.engine.state.screen.logical((position.x as f32, position.y as f32));
                self.engine.state.ui.mouse = (p.0 as i32, p.1 as i32);
                self.engine.emit(Event::Hover { x: p.0, y: p.1 });
                if let Some((dx, dy)) = self.pointer.moved(p) {
                    self.engine.emit(Event::Drag { dx, dy });
                }
                self.cursor = p;
            }
            WindowEvent::CursorLeft { .. } => self.engine.emit(Event::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => match (button, state) {
                (MouseButton::Left, ElementState::Pressed) => {
                    let (x, y) = self.cursor;
                    self.clicks.press(Pressed { at: self.on_screen, when: Instant::now(), modifiers: self.engine.state.modifiers });
                    self.engine.blur(x, y);
                    self.engine.state.pointer_captured = false;
                    let over_ui = self.engine.state.over_ui(x, y);
                    self.engine.emit(Event::Press { x, y });
                    self.pointer.press(self.cursor, over_ui || !self.engine.state.pans_with_a_press());
                }
                (MouseButton::Left, ElementState::Released) => {
                    let (x, y) = self.cursor;
                    if self.pointer.release() && self.engine.state.ui.completes_click(x as i32, y as i32) {
                        self.engine.emit(Event::Click { x, y });
                        if self.clicks.is_double() {
                            self.engine.emit(Event::DoubleClick { x, y });
                        }
                    }
                    self.engine.emit(Event::Release { x, y });
                }
                (MouseButton::Middle, ElementState::Pressed) => {
                    self.clicks.interrupt();
                    let (x, y) = self.cursor;
                    self.engine.emit(Event::MiddlePress { x, y });
                }
                (MouseButton::Middle, ElementState::Released) => self.engine.emit(Event::MiddleRelease),
                (_, ElementState::Pressed) => self.clicks.interrupt(),
                (MouseButton::Right, ElementState::Released) => {
                    let (x, y) = self.cursor;
                    self.engine.emit(Event::RightClick { x, y });
                }
                _ => {}
            },
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.engine.state.type_text(&text);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                if let Some(code) = key_code(&event.logical_key, event.physical_key) {
                    self.engine.emit(Event::KeyUp { code });
                }
                if let Some(key) = chord_key(&event, self.engine.state.modifiers.alt) {
                    self.engine.emit(Event::KeyLifted { key });
                }
            }
            WindowEvent::KeyboardInput { event: KeyEvent { state: ElementState::Pressed, .. }, is_synthetic: true, .. } => {}
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key, state: ElementState::Pressed, .. }, .. }
                if self.takes_alt_code() && self.alt_code.press(physical_key) => {}
            WindowEvent::KeyboardInput { event, .. } => {
                let alt = self.engine.state.modifiers.alt;
                let key = chord_key(&event, alt);
                let KeyEvent { logical_key, physical_key, text, repeat, .. } = event;
                if let Some(code) = key_code(&logical_key, physical_key) {
                    self.engine.emit(Event::KeyDown { code });
                }
                let command = cfg!(target_os = "macos") && self.shortcut;
                let mods = keybinds::Mods { ctrl: self.ctrl, alt, command, shortcut: self.shortcut };
                let press = if repeat { keybinds::Press::Repeated } else { keybinds::Press::First };
                if key.is_some_and(|key| self.engine.offers_key(key, mods, press)) {
                    return;
                }
                if key.is_some_and(|key| self.engine.bind(key, mods)) {
                    return;
                }
                match key.and_then(|key| self.engine.key(key, mods)) {
                    Some(keybinds::Action::Paste) => {
                        self.clipboard.request();
                        self.paste();
                    }
                    Some(action) => self.engine.perform(action),
                    None => match edit_key(&logical_key, self.shortcut) {
                        Some(edit) => {
                            let held = EditModifiers { shift: self.engine.state.modifiers.shift, ctrl: self.ctrl };
                            if let Some(copied) = self.engine.state.edit(edit, held).clipboard {
                                self.clipboard.write(copied);
                            }
                        }
                        None => {
                            if let Some(t) = text.filter(|t| !mods.type_nothing() && t.chars().all(|c| !c.is_control())) {
                                self.engine.state.type_text(&t);
                            }
                        }
                    },
                }
            }
            _ => {}
        }
    }
}
