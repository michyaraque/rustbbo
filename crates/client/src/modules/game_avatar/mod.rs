mod motion;
mod pet;
mod render;
mod rotation;
#[cfg(test)]
mod tests;

use crate::wired_effects::{EffectTarget, GlowScratch, WiredEffects};
use ahash::AHashMap;
use avatar::compose::{Composer, Gesture, Placed, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{PetExperience, PetFigureUpdate, RoomUnit, UnitKind, parse_statuses, parse_units};
use proto::wire::{Reader, WireResult};

pub use self::render::SpriteBounds;
use self::rotation::DragRotation;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};
use motion::Motion;
use pet::{PetPainter, PetUnit};

const USE_MS: f64 = 1500.0;

pub struct Unit {
    pub info: RoomUnit,
    pub figure: Vec<FigureEntry>,
    pub motion: Motion,
    pub body: i32,
    pub head: i32,
    pub posture: Option<String>,
    pub can_stand_up: bool,
    pub gesture: Option<(Gesture, Option<f64>)>,
    pub dance: Option<u8>,
    pub carry: Option<(u32, Option<f64>)>,
    pub flat_control: i32,
    pub bounds: Option<SpriteBounds>,
    pub pet: Option<Box<PetUnit>>,
}

#[derive(Default)]
pub struct Units {
    pub map: AHashMap<i32, Unit>,
}

impl Units {
    pub fn get(&self, index: i32) -> Option<&Unit> {
        self.map.get(&index)
    }
}

#[derive(Default)]
pub struct Avatars {
    composer: Composer,
    parts: Vec<Placed>,
    placeholder: Vec<FigureEntry>,
    rotation: Option<(i32, DragRotation)>,
    pet_key: String,
    glow: GlowScratch,
    image: Vec<::render::Quad>,
}

fn own_unit(state: &crate::host::State) -> Option<i32> {
    let me = state.me.as_ref()?.id;
    state.units.map.iter().find(|(_, u)| u.info.web_id == me && u.info.kind == UnitKind::User).map(|(&i, _)| i)
}

const MAX_FLAT_CONTROL: i32 = 5;

fn flat_control(actions: &[(String, String)]) -> i32 {
    actions
        .iter()
        .find(|(k, _)| k == "flatctrl")
        .and_then(|(_, v)| v.parse::<i32>().ok())
        .filter(|v| (0..=MAX_FLAT_CONTROL).contains(v))
        .unwrap_or(0)
}

fn tile_of(unit: &Unit) -> (i32, i32) {
    let p = unit.motion.position();
    (p.x.round() as i32, p.y.round() as i32)
}

impl ModuleDef<Client> for Avatars {
    const MANIFEST: Manifest = Manifest::new("game_avatar")
        .describe("Users, pets and bots in the room")
        .deps(&["game_room"])
        .packets(&[
            "Users",
            "UserUpdate",
            "UserRemove",
            "UserChange",
            "Expression",
            "Sleep",
            "Dance",
            "CarryObject",
            "UseObject",
            "PetFigureUpdate",
            "PetExperience",
        ])
        .layer(20);
}

impl Units {
    fn handle(&mut self, name: &str, r: &mut Reader, now_ms: f64, effects: &mut WiredEffects) -> WireResult<()> {
        match name {
            "Expression" => {
                let (index, kind) = (r.int()?, r.int()?);
                if let (Some(u), Some((g, ms))) = (self.map.get_mut(&index), Gesture::from_expression(kind)) {
                    u.gesture = Some((g, ms.map(|ms| now_ms + ms as f64)));
                }
            }
            "CarryObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.carry = (item > 0).then_some((item as u32, None));
                }
            }
            "UseObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.carry = (item > 0).then_some((item as u32, Some(now_ms + USE_MS)));
                }
            }
            "Dance" => {
                let (index, style) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.dance = (1..=4).contains(&style).then_some(style as u8);
                }
            }
            "Sleep" => {
                let (index, asleep) = (r.int()?, r.bool()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.gesture = asleep.then_some((Gesture::Sleep, None));
                    if let Some(pet) = &mut u.pet {
                        pet.object.set_sleeping(asleep);
                    }
                }
            }
            "Users" => {
                for info in parse_units(r)? {
                    let at = DVec3::new(info.x as f64, info.y as f64, info.z);
                    let body = info.direction;
                    let pet = (info.kind == UnitKind::Pet).then(|| Box::new(PetUnit::new(&info)));
                    let index = info.index;
                    self.map.insert(
                        index,
                        Unit {
                            figure: parse_figure(&info.figure),
                            motion: Motion::at(at),
                            body,
                            head: body,
                            posture: None,
                            can_stand_up: false,
                            gesture: None,
                            dance: None,
                            carry: None,
                            flat_control: 0,
                            bounds: None,
                            pet,
                            info,
                        },
                    );
                    effects.restore(EffectTarget::Unit(index), now_ms as i32);
                }
            }
            "UserUpdate" => {
                for s in parse_statuses(r)? {
                    let Some(u) = self.map.get_mut(&s.index) else {
                        continue;
                    };
                    let lift = s.posture.as_ref().map_or(0.0, |p| p.1);
                    let here = DVec3::new(s.x as f64, s.y as f64, s.z + lift);
                    match s.target {
                        Some((tx, ty, tz)) => u.motion.walk(here, DVec3::new(tx as f64, ty as f64, tz)),
                        None => u.motion.place(here),
                    }
                    u.body = s.body;
                    u.head = s.head;
                    u.can_stand_up = s.sit_can_stand_up;
                    u.flat_control = flat_control(&s.actions);
                    if s.actions.iter().any(|(k, _)| k == "wav") {
                        u.gesture = Some((Gesture::Wave, Some(now_ms + 5000.0)));
                    } else if s.actions.iter().any(|(k, _)| k == "sign") {
                        u.gesture = Some((Gesture::Sign, Some(now_ms + 5000.0)));
                    }
                    if let Some(pet) = &mut u.pet {
                        pet.apply_status(&s, now_ms);
                    }
                    u.posture = s.posture.map(|p| p.0);
                }
            }
            "UserRemove" => {
                let index: i32 = r.str()?.trim().parse().unwrap_or(-1);
                self.map.remove(&index);
                effects.dispose(EffectTarget::Unit(index), false);
            }
            "PetFigureUpdate" => {
                let m = PetFigureUpdate::parse(r)?;
                if let Some(pet) = self.map.get_mut(&m.room_index).and_then(|u| u.pet.as_mut()) {
                    pet.object.set_figure(&m.figure.figure_string(), m.riding);
                }
            }
            "PetExperience" => {
                let m = PetExperience::parse(r)?;
                if let Some(pet) = self.map.get_mut(&m.room_index).and_then(|u| u.pet.as_mut()) {
                    pet.object.set_experience(now_ms, m.gained);
                }
            }
            "UserChange" => {
                let index = r.int()?;
                let figure = r.string()?;
                let details = (r.str(), r.string(), r.int());
                if let Some(u) = self.map.get_mut(&index) {
                    u.figure = parse_figure(&figure);
                    u.info.figure = figure;
                    if let (Ok(_), Ok(motto), Ok(score)) = details {
                        u.info.motto = motto;
                        u.info.achievement_score = score;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Module<Client> for Avatars {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.units.map.clear();
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        if let Err(e) = state.units.handle(name, r, now_ms, &mut state.wired_effects) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => ctx.state.units.map.clear(),
            Event::Selected(Some(Target::Unit(index)))
                if Some(index) != own_unit(ctx.state) && !ctx.state.wired_environment.has_click_user_wired =>
            {
                if let Some(unit) = ctx.state.units.get(index) {
                    let (x, y) = tile_of(unit);
                    ctx.send("LookTo", |w| {
                        w.int(x).int(y);
                    });
                }
            }
            Event::Press { x, y } if ctx.state.modifiers.none() && !ctx.state.over_ui(x, y) => {
                self.rotation = None;
                let own = own_unit(ctx.state);
                let picked = crate::modules::game_room::picked_at(ctx.state, x, y);
                if let (Some(index), Some(Target::Unit(hit))) = (own, picked)
                    && index == hit
                    && let Some(unit) = ctx.state.units.get(index)
                {
                    let posture = unit.posture.as_deref();
                    if posture.is_none() || posture == Some("std") || (posture == Some("sit") && unit.can_stand_up) {
                        self.rotation = Some((index, DragRotation::new((x, y), ctx.time() * 1000.0, unit.body)));
                    }
                }
            }
            Event::Hover { x, y } => {
                let now = ctx.time() * 1000.0;
                let Some((index, rotation)) = self.rotation.as_mut() else { return };
                let direction = rotation.moved((x, y), now);
                if rotation.cancelled {
                    self.rotation = None;
                    return;
                }
                if let (Some(direction), Some(unit)) = (direction, ctx.state.units.map.get_mut(index)) {
                    unit.body = direction * 45;
                    unit.head = direction * 45;
                    ctx.state.pointer_captured = true;
                }
            }
            Event::Release { .. } => {
                let Some((index, rotation)) = self.rotation.take() else { return };
                let (Some(direction), Some(unit)) = (rotation.direction, ctx.state.units.get(index)) else { return };
                let (x, y) = DragRotation::look_at(direction, tile_of(unit));
                ctx.send("DragRotateAvatar", |w| {
                    w.int(x).int(y);
                });
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now_ms = ctx.time() * 1000.0;
        for u in ctx.state.units.map.values_mut() {
            u.motion.advance(dt as f64 * 1000.0);
            if let Some(pet) = &mut u.pet {
                pet.object.update(now_ms);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref().filter(|v| v.is_ready()), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        if self.placeholder.is_empty() {
            self.placeholder = parse_figure(render::PLACEHOLDER_FIGURE);
        }
        let mut painter = render::AvatarPainter {
            content: &boot.content.avatar,
            gamedata: &boot.gamedata,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            placeholder: &self.placeholder,
            scale: Scale::Large,
            compositions: &mut state.compositions,
            glow: &mut self.glow,
            image: &mut self.image,
            wired: Default::default(),
        };
        let scale = view.geometry.scale() as i32;
        for u in state.units.map.values_mut() {
            let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            let wired = state.wired_effects.look(EffectTarget::Unit(u.info.index)).unwrap_or_default();
            u.bounds = match &mut u.pet {
                Some(pet) => PetPainter {
                    gamedata: painter.gamedata,
                    assets: painter.assets,
                    painter: painter.painter,
                    compositions: painter.compositions,
                    glow: painter.glow,
                    scale,
                    key: &mut self.pet_key,
                }
                .paint(pet, u.info.index, at, depth, time_ms, wired),
                None => {
                    painter.wired = wired;
                    painter.paint(&mut self.composer, &mut self.parts, u, at, depth, time_ms)
                }
            };
        }
    }
}
