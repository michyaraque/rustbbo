mod ammunition;
mod counter;
mod exit;
mod own_stats;
mod status;
mod timer;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::games::GameMode;
use render::Quad;
use ui::window::Window;

use self::ammunition::Ammunition;
use self::counter::Counter;
use self::exit::Exit;
use self::own_stats::OwnStats;
use self::status::Status;
use self::timer::Timer;
use super::SnowWarEvent;
use super::pictures::show_default_pictures;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::{WindowPainter, autosize};

const MARGIN: i32 = 10;
const REFERENCE_FRAME_MS: f64 = 1000.0 / 60.0;

struct Hud {
    exit: Exit,
    ammunition: Ammunition,
    own_stats: OwnStats,
    status: Status,
    timer: Timer,
    counter: Option<Counter>,
    subturns: i32,
}

#[derive(Default)]
pub struct MatchHud {
    hud: Option<Box<Hud>>,
}

impl ModuleDef<Client> for MatchHud {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_hud")
        .views(views::VIEWS)
        .describe("Interface of a snowball fight match")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(84);
}

struct Pane {
    window: Window,
    is_unsettled: bool,
}

impl Pane {
    fn open(state: &mut State, view: &str) -> Option<Self> {
        let mut root = state.instantiate(view)?;
        show_default_pictures(&mut root);
        let mut window = Window::new(root);
        window.anchored = true;
        Some(Self { window, is_unsettled: true })
    }

    fn at(&mut self, x: i32, y: i32) {
        let rect = self.window.root.rect;
        self.window.origin = (x - rect.x, y - rect.y);
    }

    fn size(&self) -> (i32, i32) {
        (self.window.root.rect.w, self.window.root.rect.h)
    }

    fn draw(&mut self, state: &mut State, frame: &mut Frame, bitmaps: &[(&str, &[Quad])]) {
        let Some(boot) = state.boot.as_ref() else { return };
        if std::mem::take(&mut self.is_unsettled) {
            autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(bitmaps)
            .without_placeholders()
            .window(&mut self.window, &mut state.ui);
    }
}

impl Hud {
    fn open(state: &mut State, now_ms: f64) -> Option<Box<Self>> {
        let mode = state.snow_war.mode;
        Some(Box::new(Self {
            exit: Exit::open(state)?,
            ammunition: Ammunition::open(state, now_ms)?,
            own_stats: OwnStats::open(state)?,
            status: Status::open(state, mode)?,
            timer: Timer::open(state)?,
            counter: Counter::open(state),
            subturns: 0,
        }))
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.exit.click(ctx.state, x, y) {
            ctx.state.snow_war.exit_match(ctx.bus);
        }
    }

    fn advance(&mut self, state: &State, dt_ms: f64) {
        let Some(playing) = state.snow_war.playing.as_deref() else { return };
        let subturns = playing.game.subturns_played();
        let is_updated = !state.snow_war.is_running() || subturns != self.subturns;
        self.subturns = subturns;
        if !is_updated {
            return;
        }
        if let Some(human) = playing.own_human() {
            self.own_stats.update(human.score, human.hit_points);
            self.ammunition.update(human.snowballs);
        }
        let dt_ms = if state.snow_war.is_running() { REFERENCE_FRAME_MS } else { dt_ms };
        self.own_stats.advance(dt_ms);
        self.status.update(state, playing);
        self.timer.fade_indicator();
        if self.counter.as_mut().is_some_and(|counter| counter.advance(dt_ms)) {
            self.counter = None;
        }
    }

    fn draw(&mut self, state: &mut State, now_ms: f64, frame: &mut Frame) {
        let desktop = state.screen.size();
        self.ammunition.draw(state, desktop, now_ms, frame);
        self.own_stats.draw(state, desktop, frame);
        self.status.draw(state, desktop, now_ms, frame);
        self.timer.draw(state, desktop, now_ms, frame);
        if let Some(counter) = self.counter.as_mut() {
            counter.draw(state, desktop, frame);
        }
        self.exit.draw(state, frame);
    }
}

impl MatchHud {
    fn close(&mut self, state: &mut State) {
        if let Some(mut hud) = self.hud.take() {
            hud.status.close(state);
        }
    }
}

impl Module<Client> for MatchHud {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::SnowWar(SnowWarEvent::StageStarting { .. }) => {
                self.close(ctx.state);
                self.hud = Hud::open(ctx.state, ctx.bus.time * 1000.0);
                return;
            }
            Event::SnowWar(SnowWarEvent::ResultsOpened | SnowWarEvent::ArenaLeft) | Event::Disconnected { .. } => {
                return self.close(ctx.state);
            }
            _ => {}
        }
        let Some(hud) = self.hud.as_deref_mut() else { return };
        match event {
            Event::SnowWar(event) => match event {
                SnowWarEvent::TimeLeft(seconds) => hud.timer.show(*seconds, ctx.bus.time * 1000.0),
                SnowWarEvent::OutOfSync(desync) => hud.timer.alarm(*desync),
                SnowWarEvent::OwnScoreGained => hud.own_stats.flash(own_stats::Flash::Gained),
                SnowWarEvent::OwnScoreLost => hud.own_stats.flash(own_stats::Flash::Lost),
                SnowWarEvent::SnowballWaitStarted => hud.ammunition.wait(ctx.bus.time * 1000.0),
                SnowWarEvent::SnowballWaitOver => hud.ammunition.stop_waiting(),
                _ => {}
            },
            Event::Press { x, y } => {
                hud.exit.press(ctx.state, *x as i32, *y as i32);
                if hud.ammunition.is_button_at(ctx.state, *x as i32, *y as i32) {
                    ctx.state.snow_war.press_snowball_button(ctx.bus);
                }
            }
            Event::Release { .. } => {
                hud.exit.release();
                ctx.state.snow_war.release_snowball_button();
            }
            Event::Hover { x, y } => {
                hud.exit.hover(*x as i32, *y as i32);
                if !hud.ammunition.is_button_at(ctx.state, *x as i32, *y as i32) {
                    ctx.state.snow_war.release_snowball_button();
                }
            }
            Event::Click { x, y } => hud.click(ctx, *x as i32, *y as i32),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some(hud) = self.hud.as_deref_mut() {
            hud.advance(ctx.state, f64::from(dt) * 1000.0);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(hud) = self.hud.as_deref_mut() {
            hud.draw(ctx.state, ctx.bus.time * 1000.0, frame);
        }
    }
}

fn is_cooperative(mode: GameMode) -> bool {
    mode == GameMode::Cooperative
}
