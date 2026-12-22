mod camera;
mod darkness;
mod effects;
mod objects;
mod overlay;
mod speech;
mod views;

use assets::gamedata::Gamedata;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CinematicOperation, CinematicOperations, CinematicSpeech, RoomObjectCategory, RoomObjectRef, SpeechResult, UnitKind,
    WiredCinematicSkip, WiredCinematicSpeechResult,
};
use proto::wire::Reader;
use render::{Quad, SceneFilter};
use ui::layout::localize;
use ui::skin::Rect;
use ui::window::{Context, Pointer, Window};

use self::camera::Camera;
use self::darkness::{Dark, View};
use self::effects::{Camera as Direction, Effects};
use self::objects::{Figures, RoomStage};
use self::overlay::Overlay;
use self::speech::{Area, Moment, Portrait, Progress, Reply, Sight, Speaker, Speech};
use crate::host::{Boot, Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::wired::cinematic::{Phase, bar_height};

const BARS_MS: f64 = 350.0;
const SCREEN_MARGIN: i32 = 12;
const INDICATOR: &str = "cinematic_indicator";
const INDICATOR_ICON: &str = "cinematic_indicator_icon";
const INDICATOR_SHEET: &str = "cinematic_camera_indicator";
const INDICATOR_TEXT: &str = "${wired.cinematic.indicator}";
const INDICATOR_FRAME_MS: f64 = 150.0;
const SKIP: &str = "cinematic_skip";
const SKIP_TEXT: &str = "cinematic_skip_text";
const SKIP_ICON: &str = "cinematic_skip_icon";
const SKIP_SHEET: &str = "cinematic_camera_skip";
const SKIP_CAPTION: &str = "${wired.cinematic.skip}";
const SKIP_PADDING: i32 = 6;
const EFFECT_LAYERS: [&str; 2] = ["cinematic_effects", "cinematic_bars"];

struct Titles {
    indicator: Window,
    skip: Window,
}

#[derive(Default)]
pub struct Cinematics {
    pending: Vec<CinematicOperation>,
    camera: Camera,
    effects: Effects,
    dark: Option<Dark>,
    speeches: Vec<Speech>,
    figures: Figures,
    bars: f64,
    reel_ms: f64,
    scale_before: f32,
    titles: Option<Titles>,
    taken: Vec<Area>,
}

impl ModuleDef<Client> for Cinematics {
    const MANIFEST: Manifest = Manifest::new("game_wired_cinematics")
        .views(views::VIEWS)
        .describe("Wired cinematic camera, screen effects, darkness and speeches")
        .deps(&["game_room"])
        .autoload(46)
        .layer(83)
        .packets(&["WiredCinematicOperations"]);
}

fn unit_size(state: &State) -> f64 {
    state.room.as_ref().map_or(1.0, |view| view.geometry.scale())
}

fn speaker(state: &State, gamedata: &Gamedata, object: RoomObjectRef) -> Option<Speaker> {
    let furni = |kind: Option<&assets::gamedata::FurniType>| {
        kind.map(|k| Speaker { name: k.name.to_string(), portrait: Portrait::Furni(k.classname.to_string()) })
    };
    match object.category {
        RoomObjectCategory::User => {
            let info = &state.units.get(object.id)?.info;
            let portrait = if info.kind == UnitKind::Pet { Portrait::pet(&info.figure) } else { Portrait::avatar(&info.figure) };
            Some(Speaker { name: info.name.clone(), portrait })
        }
        RoomObjectCategory::Furniture => furni(gamedata.furnidata.floor(state.furni.floor.get(&object.id)?.object.type_id)),
        RoomObjectCategory::WallItem => furni(gamedata.furnidata.wall(state.furni.wall.get(&object.id)?.type_id)),
        RoomObjectCategory::Other(_) => None,
    }
}

fn send(ctx: &mut Ctx, reply: Reply) {
    let Some(room_id) = ctx.state.room.as_ref().map(|r| r.room_id) else { return };
    ctx.post(&WiredCinematicSpeechResult { room_id, message_id: reply.message_id, result: reply.result });
}

impl Cinematics {
    fn reset(&mut self, state: &mut State) {
        *self = Self::default();
        state.cinematic = Default::default();
    }

    fn direction(state: &State) -> Direction {
        if state.cinematic.is_running() { Direction::Directed } else { Direction::Free }
    }

    fn zoom(&mut self, ctx: &mut Ctx, boot: &Boot, scale: f64, duration_ms: i32) {
        ctx.state.cinematic.zooming = true;
        let mut stage = RoomStage { state: ctx.state, boot, figures: &mut self.figures };
        self.camera.zoom(&mut stage, scale, duration_ms);
    }

    fn finish(&mut self, state: &mut State) {
        self.camera.stop_zoom();
        state.screen.scale_about_center(self.scale_before);
        state.cinematic.phase = Phase::Idle;
        state.cinematic.zooming = false;
    }

    fn say(&mut self, ctx: &mut Ctx, boot: &Boot, order: CinematicSpeech) {
        if let Some(speech) = self.speeches.iter_mut().find(|s| s.speaker == order.speaker) {
            return speech.replace(order);
        }
        match speaker(ctx.state, &boot.gamedata, order.speaker) {
            Some(speaker) => self.speeches.push(Speech::new(&boot.content.ui.cinematic.speech.root, order, speaker)),
            None => send(ctx, Reply { message_id: order.message_id, result: SpeechResult::Cancel }),
        }
    }

    fn apply(&mut self, ctx: &mut Ctx, boot: &Boot, operation: CinematicOperation) {
        let running = ctx.state.cinematic.is_running();
        match operation {
            CinematicOperation::Start(start) => {
                if !ctx.state.cinematic.controls_camera() {
                    self.scale_before = ctx.state.screen.room_scale;
                }
                ctx.state.cinematic.phase = Phase::Running(start);
                self.zoom(ctx, boot, camera::percent(start.zoom_percent), start.duration_ms);
            }
            CinematicOperation::Stop { duration_ms, stop_effects } => {
                self.speeches.iter_mut().for_each(Speech::close);
                if stop_effects {
                    self.effects.clear();
                    if let Some(dark) = &mut self.dark {
                        dark.lift_quickly();
                    }
                }
                if running {
                    self.camera.rest();
                    ctx.state.cinematic.phase = Phase::Ending;
                    self.zoom(ctx, boot, self.scale_before.into(), duration_ms);
                    if !self.camera.is_zooming() {
                        self.finish(ctx.state);
                    }
                }
            }
            CinematicOperation::Effect(fx) => self.effects.apply(&fx, Self::direction(ctx.state)),
            CinematicOperation::Darkness(order) => {
                let state = &*ctx.state;
                self.dark = Dark::update(self.dark.take(), &order, |object| objects::anchor(state, object), unit_size(state));
            }
            _ if !running => {}
            CinematicOperation::Shake { duration_ms, strength } => self.camera.tremble(duration_ms, strength),
            CinematicOperation::Move(order) => {
                let stage = RoomStage { state: ctx.state, boot, figures: &mut self.figures };
                self.camera.travel(&stage, &order);
            }
            CinematicOperation::Follow(target) => self.camera.follow(target),
            CinematicOperation::Zoom { duration_ms, zoom_percent } => self.zoom(ctx, boot, camera::percent(zoom_percent), duration_ms),
            CinematicOperation::Speech(order) => self.say(ctx, boot, order),
            CinematicOperation::CloseSpeech(speaker) => {
                if let Some(speech) = self.speeches.iter_mut().find(|s| s.speaker == speaker) {
                    speech.close();
                }
            }
        }
    }

    fn advance_camera(&mut self, state: &mut State, boot: &Boot, dt_ms: f64) {
        if self.camera.is_zooming() && !state.cinematic.zooming {
            self.camera.stop_zoom();
            if state.cinematic.phase == Phase::Ending {
                self.finish(state);
            }
        }
        let mut stage = RoomStage { state, boot, figures: &mut self.figures };
        let tremor = self.camera.advance(&mut stage, dt_ms);
        if state.cinematic.phase == Phase::Ending && !self.camera.is_zooming() {
            self.finish(state);
        }
        state.cinematic.zooming = self.camera.is_zooming();
        let shake = self.effects.advance(dt_ms, Self::direction(state), state.screen.room_scale.into());
        state.screen.place_camera([(tremor[0] + shake[0]) as f32, (tremor[1] + shake[1]) as f32]);
    }

    fn advance_darkness(&mut self, state: &mut State, dt_ms: f64) {
        self.dark = self.dark.take().and_then(|mut dark| dark.advance(dt_ms / 1000.0).then_some(dark));
        state.cinematic.lit = self.dark.as_ref().and_then(|dark| {
            let target = objects::target(dark.target);
            dark.lit(target.filter(|_| objects::exists(state, dark.target)), objects::anchor(state, dark.target), unit_size(state))
        });
    }

    fn sight(&mut self, state: &mut State, boot: &Boot, object: RoomObjectRef) -> Option<Sight> {
        let [x, y] = objects::location(state, object)?;
        let bounds = self.figures.face(state, boot, object)?;
        let (center, scale) = (state.screen.center(), f64::from(state.screen.room_scale));
        let location = [f64::from(center[0]) + x * scale, f64::from(center[1]) + y * scale];
        let body = Area {
            x: location[0] + bounds.left * scale,
            y: location[1] + bounds.top * scale,
            w: (bounds.right - bounds.left) * scale,
            h: (bounds.bottom - bounds.top) * scale,
        };
        Some(Sight { location, body, unit: scale * unit_size(state) })
    }

    fn advance_speeches(&mut self, ctx: &mut Ctx, boot: &Boot, dt_ms: f64) {
        let (width, height) = ctx.state.screen.size();
        let bar = bar_height(height, self.bars);
        let screen = Area {
            x: SCREEN_MARGIN.into(),
            y: (bar + SCREEN_MARGIN).into(),
            w: (width - SCREEN_MARGIN * 2).max(1).into(),
            h: (height - (bar + SCREEN_MARGIN) * 2).max(1).into(),
        };
        let now_ms = ctx.time() * 1000.0;
        let mut taken = std::mem::take(&mut self.taken);
        taken.clear();
        let mut speeches = std::mem::take(&mut self.speeches);
        for index in (0..speeches.len()).rev() {
            let speech = &mut speeches[index];
            if !objects::exists(ctx.state, speech.speaker) {
                speech.cancel().for_each(|reply| send(ctx, reply));
            }
            let sight = self.sight(ctx.state, boot, speech.speaker);
            let mut moment = Moment { ui: &boot.content.ui, text: &mut ctx.state.text, screen, now_ms, dt_ms };
            match speech.advance(&mut moment, sight, &mut taken) {
                Progress::Going(reply) => reply.into_iter().for_each(|reply| send(ctx, reply)),
                Progress::Gone => {
                    let next = speech.take_waiting();
                    let speaker = next.as_ref().and_then(|order| speaker(ctx.state, &boot.gamedata, order.speaker));
                    match (next, speaker) {
                        (Some(order), Some(speaker)) => speech.restart(&boot.content.ui.cinematic.speech.root, order, speaker),
                        (next, _) => {
                            if let Some(order) = next {
                                send(ctx, Reply { message_id: order.message_id, result: SpeechResult::Cancel });
                            }
                            speeches.remove(index);
                        }
                    }
                }
            }
        }
        self.speeches = speeches;
        self.taken = taken;
    }

    fn may_skip(state: &State) -> bool {
        let editor = state.wired_permissions.can_modify && !state.preferences.wired.play_test;
        state.cinematic.is_running() && (state.cinematic.allows_skip() || editor)
    }

    fn titles(boot: &Boot, state: &mut State) -> Titles {
        let ui = &boot.content.ui;
        let caption = |text: &str| localize(text, |key| boot.gamedata.texts.get(key));
        let mut root = ui.cinematic.camera.root.clone();
        for layer in EFFECT_LAYERS {
            root.take(layer);
        }
        let mut skip = Window::new(root.take(SKIP).unwrap_or_default()).in_context(Context::Widgets);
        skip.root.visible = true;
        skip.caption(SKIP_TEXT, caption(SKIP_CAPTION));
        let mut indicator = Window::new(root);
        indicator.caption(INDICATOR, caption(INDICATOR_TEXT));
        crate::windows::autosize(&mut skip, ui, &mut state.text);
        let width = skip.root.find(SKIP_TEXT).map_or(0, |text| text.rect.x + text.rect.w) + SKIP_PADDING;
        let height = skip.root.rect.h;
        skip.root.resize(width, height);
        Titles { indicator, skip }
    }

    fn draw_titles(&mut self, state: &mut State, boot: &Boot, frame: &mut Frame, bar: i32) {
        let ui = &boot.content.ui;
        let Titles { indicator, skip } = self.titles.get_or_insert_with(|| Self::titles(boot, state));
        let middle = |size: i32, least: i32| ((f64::from(bar - size) / 2.0).round() as i32).max(least);
        let mut icon_width = 0;
        for name in [INDICATOR, INDICATOR_ICON] {
            if let Some(node) = indicator.node_mut(name) {
                node.rect.y = middle(node.rect.h, 1);
                node.blend = self.bars as f32;
                icon_width = node.rect.w;
            }
        }
        let image = |state: &mut State, name: &str| state.assets.image(name, || ui.url(name));
        let reel = image(state, INDICATOR_SHEET).and_then(|sheet| {
            let frames = i32::from(sheet.w) / icon_width.max(1);
            let shown = (self.reel_ms / INDICATOR_FRAME_MS) as i32 % frames.max(1);
            sheet.sub((shown * icon_width) as u16, 0, icon_width as u16, sheet.h)
        });
        let reel = reel.map(|tex| Quad::sprite(tex, 0.0, 0.0, false));
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(INDICATOR_ICON, reel.as_slice())])
            .paint(&indicator.root, (0, 0));
        skip.visible = Self::may_skip(state);
        if skip.visible {
            let icon = image(state, SKIP_SHEET).map(|tex| Quad::sprite(tex, 0.0, 0.0, false));
            let rect = skip.root.rect;
            let x = (f64::from(state.screen.size().0 - rect.w) / 2.0).round() as i32;
            skip.origin = (x - rect.x, middle(rect.h, 0) - rect.y);
            let start = frame.overlay.quads.len();
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&[(SKIP_ICON, icon.as_slice())])
                .window(skip, &mut state.ui);
            for quad in &mut frame.overlay.quads[start..] {
                quad.opacity *= self.bars as f32;
            }
        }
    }
}

impl Module<Client> for Cinematics {
    fn unload(&mut self, ctx: &mut Ctx) {
        self.reset(ctx.state);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let message = match CinematicOperations::parse(r) {
            Ok(message) => message,
            Err(e) => return log::warn!("{name}: {e}"),
        };
        if ctx.state.room.as_ref().is_some_and(|room| room.room_id == message.room_id) {
            self.pending.extend(message.operations);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft | Event::RoomEntered { .. } => self.reset(ctx.state),
            Event::Hover { x, y } => {
                if let Some(titles) = &mut self.titles {
                    titles.skip.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let skipped = self.titles.as_ref().is_some_and(|t| t.skip.accepts(&ctx.state.ui, x, y));
                if skipped && Self::may_skip(ctx.state) {
                    return ctx.post(&WiredCinematicSkip);
                }
                if let Some(reply) = self.speeches.iter_mut().find_map(|s| s.click(ctx.state, x, y)) {
                    send(ctx, reply);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if !ctx.state.room.as_ref().is_some_and(|room| room.is_ready()) {
            return;
        }
        for operation in std::mem::take(&mut self.pending) {
            self.apply(ctx, &boot, operation);
        }
        let dt_ms = f64::from(dt) * 1000.0;
        self.advance_camera(ctx.state, &boot, dt_ms);
        self.advance_darkness(ctx.state, dt_ms);
        let step = dt_ms / BARS_MS;
        self.bars = (self.bars + if ctx.state.cinematic.is_running() { step } else { -step }).clamp(0.0, 1.0);
        self.reel_ms = if self.bars > 0.0 { self.reel_ms + dt_ms } else { 0.0 };
        self.advance_speeches(ctx, &boot, dt_ms);
        self.figures.retain(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        if !state.room.as_ref().is_some_and(|room| room.is_ready()) {
            return;
        }
        let (center, unit) = (state.screen.center().map(f64::from), unit_size(state));
        let view = View { origin: center, scale: state.screen.room_scale.into(), unit };
        let darkness = self.dark.as_ref().map(|dark| dark.filter(objects::anchor(state, dark.target), view));
        frame.painter.set_scene(SceneFilter { blur: overlay::blur(self.effects.iter()), darkness: darkness.filter(|d| d.opacity > 0.0) });
        let size = state.screen.size();
        let bar = bar_height(size.1, self.bars);
        let mut overlay = Overlay { out: &mut frame.overlay, white: state.screen.white, size };
        for effect in self.effects.iter() {
            overlay.effect(effect);
        }
        if self.bars > 0.0 {
            overlay.bars(bar);
            for y in [0, size.1 - bar] {
                state.ui.claim_rect(Rect::new(0, y, size.0, bar), Pointer::Arrow);
            }
            self.draw_titles(state, &boot, frame, bar);
        }
        for speech in &mut self.speeches {
            speech.draw(&boot, state, &mut frame.overlay);
        }
    }
}
