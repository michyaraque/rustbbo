pub mod avatar_effects;
mod carry;
mod actions;
mod additions;
mod blocking;
pub mod decorating;
pub mod bot_skills;
pub mod editor;
pub mod effects;
mod experience;
mod habbicon;
mod look;
pub mod menu;
pub mod moving;
mod overhead;
mod pet;
mod placing;
pub mod game;
pub mod render;
mod rotation;
mod small;
#[cfg(test)]
mod tests;

use crate::imaging::effect_library::EffectLibrary;
use crate::wired::effects::{EffectTarget, GlowScratch, WiredEffects};
use ahash::AHashMap;
use avatar::compose::{Composer, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{
    BlockUpdate, FavoriteMembershipUpdate, MovePoint, MoveType, PetExperience, PetFigureUpdate, PetLevelUpdate, PetStatusUpdate, PostureUpdate, RoomUnit, UnitKind, WiredMovements, WornCollectibles, parse_statuses, parse_units,
    parse_wired_movements,
};

use crate::modules::game_room::RoomView;
use proto::wire::{Reader, WireResult};

pub use self::render::SpriteBounds;
use self::rotation::DragRotation;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};
use overhead::leading_int;
use pet::{PetPainter, PetUnit};
use room::motion::{Move, MovingObject};
use room::wired_effect::Look as WiredLook;

const SMALL_SCALE_LIMIT: i32 = 48;
const POSTURE_DEFAULT: &str = "std";
const MUTED_BUBBLES: &str = "avatar.ignored.bubble.enabled";
pub(super) const POSTURE_WALK: &str = "mv";

pub struct Unit {
    pub info: RoomUnit,
    pub figure: Vec<FigureEntry>,
    pub motion: MovingObject,
    pub body: i32,
    pub head: i32,
    pub posture: Option<String>,
    pub can_stand_up: bool,
    pub actions: actions::UnitActions,
    pub additions: additions::Additions,
    pub dance: Option<u8>,
    pub carry: Option<carry::CarriedItem>,
    pub flat_control: i32,
    pub bounds: Option<SpriteBounds>,
    pub pet: Option<Box<PetUnit>>,
    pub effect: UnitEffect,
    pub base_y: f64,
    pub habbicon: habbicon::HabbiconState,
    pub look: look::Look,
    pub blocked: bool,
    concealed: Option<Box<RoomUnit>>,
    pub game: Option<game::GameLook>,
}

impl Unit {
    pub fn new(info: RoomUnit, now_ms: f64) -> Self {
        Self {
            figure: parse_figure(&info.figure),
            motion: MovingObject::at(DVec3::new(info.x as f64, info.y as f64, info.z)),
            body: info.direction,
            head: info.direction,
            posture: None,
            can_stand_up: false,
            actions: actions::UnitActions::new(info.index, now_ms),
            additions: Default::default(),
            dance: None,
            carry: None,
            flat_control: 0,
            bounds: None,
            pet: (info.kind == UnitKind::Pet).then(|| Box::new(PetUnit::new(&info))),
            effect: UnitEffect::default(),
            base_y: 0.0,
            habbicon: Default::default(),
            look: Default::default(),
            blocked: false,
            concealed: None,
            game: None,
            info,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UnitEffect {
    pub id: u32,
    pub since_ms: f64,
    pending: Option<(u32, f64)>,
}

const EFFECT_SPLASH: u32 = 28;
const EFFECT_SWIM: u32 = 29;
const EFFECT_SPLASH_DARK: u32 = 184;
const EFFECT_SWIM_DARK: u32 = 185;
const EFFECT_SPLASH_MS: f64 = 500.0;

impl UnitEffect {
    fn set(&mut self, id: u32, now_ms: f64) {
        if self.id != id {
            self.id = id;
            self.since_ms = now_ms;
        }
    }

    pub fn update(&mut self, effect: u32, delay_ms: u32, now_ms: f64) {
        let splash = now_ms + EFFECT_SPLASH_MS;
        let shown = match effect {
            EFFECT_SPLASH => {
                self.pending = Some((EFFECT_SWIM, splash));
                effect
            }
            EFFECT_SPLASH_DARK => {
                self.pending = Some((EFFECT_SWIM_DARK, splash));
                effect
            }
            _ if self.id == EFFECT_SWIM => {
                self.pending = Some((effect, splash));
                EFFECT_SPLASH
            }
            _ if self.id == EFFECT_SWIM_DARK => {
                self.pending = Some((effect, splash));
                EFFECT_SPLASH_DARK
            }
            _ if delay_ms == 0 => {
                self.pending = None;
                effect
            }
            _ => {
                self.pending = Some((effect, now_ms + delay_ms as f64));
                return;
            }
        };
        self.set(shown, now_ms);
    }

    pub fn tick(&mut self, now_ms: f64) {
        if let Some((effect, at)) = self.pending
            && now_ms > at
        {
            self.pending = None;
            self.set(effect, now_ms);
        }
    }
}

#[derive(Default)]
pub struct Units {
    pub map: AHashMap<i32, Unit>,
    pub moving: Option<moving::UnitMove>,
}

impl Units {
    pub fn get(&self, index: i32) -> Option<&Unit> {
        self.map.get(&index)
    }
}

#[derive(Default)]
pub struct Avatars {
    composer: Composer,
    placeholder: Vec<FigureEntry>,
    rotation: Option<(i32, DragRotation)>,
    pet_key: String,
    glow: GlowScratch,
    image: Vec<::render::Quad>,
    effects: EffectLibrary,
    preview: placing::Preview,
    icon: crate::scene::painter::Painter,
    guides: overhead::Guides,
    scratch: ::render::DrawList,
}

fn set_move_posture(u: &mut Unit, kind: MoveType) {
    let slid = |current: &str| if current == POSTURE_WALK { POSTURE_DEFAULT.to_string() } else { current.to_string() };
    if let Some(pet) = &mut u.pet {
        if pet.object.figure.type_id == Some(pet::MONSTERPLANT) {
            return;
        }
        let posture = match kind {
            MoveType::Move => POSTURE_WALK.to_string(),
            MoveType::Slide => slid(&pet.object.posture),
        };
        pet.object.set_posture(&posture);
        return;
    }
    u.posture = Some(match kind {
        MoveType::Move => POSTURE_WALK.to_string(),
        MoveType::Slide => slid(u.posture.as_deref().unwrap_or_default()),
    });
}

fn wired_movements(units: &mut Units, view: &RoomView, m: &WiredMovements, now: i64) {
    let point = |p: MovePoint| view.round_location(DVec3::new(p.x as f64, p.y as f64, p.z));
    for mv in &m.user_moves {
        let Some(u) = units.map.get_mut(&mv.user_index) else { continue };
        let (body, head) = ((mv.body_direction % 8) * 45, (mv.head_direction % 8) * 45);
        u.can_stand_up = mv.move_type == MoveType::Slide && u.can_stand_up;
        u.body = body;
        u.head = head;
        if let Some(pet) = &mut u.pet {
            pet.object.set_direction(body, head);
        }
        let step = Move {
            target: Some(point(mv.target)),
            animation_time: Some(i64::from(mv.animation_time)),
            overshoot: None,
            curve: mv.jump_power.map(f64::from),
        };
        u.motion.move_to(point(mv.source), step, now);
        set_move_posture(u, mv.move_type);
    }
    for d in &m.user_direction_updates {
        let Some(u) = units.map.get_mut(&d.user_index) else { continue };
        let body = (d.body_direction % 8) * 45;
        u.body = body;
        u.head = body;
        if let Some(pet) = &mut u.pet {
            pet.object.set_direction(body, body);
        }
    }
}

fn roller_slide(units: &mut Units, view: &RoomView, m: &proto::messages::SlideObjectBundle, now: i64) {
    let Some((slide, kind)) = m.avatar else { return };
    let Some(u) = units.map.get_mut(&slide.id) else { return };
    let point = |(x, y, z): (i32, i32, f64)| view.fixed_user_location(DVec3::new(x as f64, y as f64, z));
    u.motion.move_to(point(slide.source), Move::to(Some(point(slide.target))), now);
    u.can_stand_up = false;
    set_move_posture(u, kind);
}

pub fn own_unit(state: &crate::host::State) -> Option<i32> {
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
            "UserTyping",
            "GamePlayerValue",
            "Chat",
            "Shout",
            "Whisper",
            "Dance",
            "AvatarEffect",
            "CarryObject",
            "UseObject",
            "PetFigureUpdate",
            "PetStatusUpdate",
            "PetLevelUpdate",
            "PetExperience",
            "WiredMovements",
            "SlideObjectBundle",
            "GuideSessionStarted",
            "GuideSessionEnded",
            "GuideSessionError",
            "FavoriteMembershipUpdate",
            "BlockUserUpdate",
        ])
        .layer(20);
}

impl Units {
    fn handle(&mut self, name: &str, r: &mut Reader, now_ms: f64, effects: &mut WiredEffects) -> WireResult<()> {
        match name {
            "Expression" => {
                let (index, kind) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.actions.set_expression(kind, now_ms);
                }
            }
            "UserTyping" => {
                let (index, typing) = (r.int()?, r.int()? == 1);
                if let Some(u) = self.map.get_mut(&index) {
                    u.actions.typing = typing;
                }
            }
            "GamePlayerValue" => {
                let (index, value) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.actions.set_number(value, now_ms);
                }
            }
            "AvatarEffect" => {
                let (index, effect, delay) = (r.int()?, r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.effect.update(effect.max(0) as u32, delay.max(0) as u32, now_ms);
                }
            }
            "CarryObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.carry = carry::CarriedItem::received(item, now_ms);
                }
            }
            "UseObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(carried) = self.map.get_mut(&index).and_then(|u| u.carry.as_mut()) {
                    carried.set_used(item);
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
                    u.actions.sleeping = asleep;
                    if let Some(pet) = &mut u.pet {
                        pet.object.set_sleeping(asleep);
                    }
                }
            }
            "Users" => {
                for info in parse_units(r)? {
                    let index = info.index;
                    self.map.insert(index, Unit::new(info, now_ms));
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
                    let target = s.target.map(|(tx, ty, tz)| DVec3::new(tx as f64, ty as f64, tz));
                    u.motion.move_to(here, Move::to(target), now_ms as i64);
                    u.base_y = lift;
                    u.body = s.body;
                    u.head = s.head;
                    u.can_stand_up = s.sit_can_stand_up;
                    u.flat_control = flat_control(&s.actions);
                    if let Some(sign) = s.actions.iter().find(|(k, _)| k == "sign").map(|(_, v)| leading_int(v)) {
                        u.actions.set_sign(sign, now_ms);
                    }
                    if let Some(pet) = &mut u.pet {
                        pet.apply_status(&s, now_ms);
                    }
                    match s.posture_update {
                        PostureUpdate::Set { ref posture, .. } => u.posture = Some(posture.clone()),
                        PostureUpdate::Default => u.posture = Some(POSTURE_DEFAULT.into()),
                        PostureUpdate::Keep => {}
                    }
                }
            }
            "UserRemove" => {
                let index: i32 = r.str()?.trim().parse().unwrap_or(-1);
                self.map.remove(&index);
                effects.dispose(EffectTarget::Unit(index), false);
            }
            "PetFigureUpdate" => {
                let m = PetFigureUpdate::parse(r)?;
                if let Some(unit) = self.map.get_mut(&m.room_index) {
                    unit.info.figure = m.figure.figure_string();
                    if let Some(info) = &mut unit.info.pet {
                        (info.has_saddle, info.riding) = (m.has_saddle, m.riding);
                    }
                    if let Some(pet) = &mut unit.pet {
                        pet.object.set_figure(&unit.info.figure, m.riding);
                    }
                }
            }
            "PetStatusUpdate" => {
                let m = PetStatusUpdate::parse(r)?;
                if let Some(info) = self.map.get_mut(&m.room_index).and_then(|u| u.info.pet.as_mut()) {
                    (info.can_breed, info.can_harvest, info.can_revive) = (m.can_breed, m.can_harvest, m.can_revive);
                    info.has_breeding_permission = m.has_breeding_permission;
                }
            }
            "PetLevelUpdate" => {
                let m = PetLevelUpdate::parse(r)?;
                if let Some(info) = self.map.get_mut(&m.room_index).and_then(|u| u.info.pet.as_mut()) {
                    info.level = m.level;
                }
            }
            "PetExperience" => {
                let m = PetExperience::parse(r)?;
                if let Some(pet) = self.map.get_mut(&m.room_index).and_then(|u| u.pet.as_mut()) {
                    pet.object.set_experience(now_ms, m.gained);
                }
            }
            "FavoriteMembershipUpdate" => {
                let m = FavoriteMembershipUpdate::parse(r)?;
                if let Some(info) = self.map.get_mut(&m.room_index).map(Unit::info_mut) {
                    (info.group_id, info.group_name) = (m.group_id, m.group_name);
                }
            }
            "UserChange" => {
                let index = r.int()?;
                let figure = r.string()?;
                let details = (r.str(), r.string(), r.int());
                let worn = WornCollectibles::parse(r);
                if let Some(u) = self.map.get_mut(&index) {
                    u.figure = parse_figure(&figure);
                    u.look.forget();
                    let info = u.info_mut();
                    info.figure = figure;
                    if let (Ok(_), Ok(motto), Ok(score)) = details {
                        info.motto = motto;
                        info.achievement_score = score;
                    }
                    if let Ok(worn) = worn {
                        info.collectibles = worn;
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
        if name == "SlideObjectBundle" {
            if let (Ok(m), Some(view)) = (proto::messages::SlideObjectBundle::parse(r), state.room.as_ref()) {
                roller_slide(&mut state.units, view, &m, now_ms as i64);
            }
            return;
        }
        if name == "WiredMovements" {
            if let (Ok(m), Some(view)) = (parse_wired_movements(r), state.room.as_ref()) {
                wired_movements(&mut state.units, view, &m, now_ms as i64);
            }
            return;
        }
        match name {
            "Chat" | "Shout" | "Whisper" => {
                if let Ok(m) = proto::messages::Chat::parse(r) {
                    let own = own_unit(state);
                    overhead::chat(&mut state.units, own, name == "Whisper", &m, now_ms);
                }
                return;
            }
            "GuideSessionStarted" => {
                if let Err(e) = self.guides.started(r) {
                    log::warn!("{name}: {e}");
                }
                return;
            }
            "GuideSessionEnded" | "GuideSessionError" => return self.guides.clear(),
            "BlockUserUpdate" => {
                match BlockUpdate::parse(r) {
                    Ok(BlockUpdate::Blocked(id)) => state.units.block(id),
                    Ok(BlockUpdate::Unblocked(id)) => state.units.unblock(id),
                    _ => {}
                }
                return;
            }
            _ => {}
        }
        if let Err(e) = state.units.handle(name, r, now_ms, &mut state.wired_effects) {
            log::warn!("{name}: {e}");
        }
        if name == "Users" {
            state.units.mark_blocked(&state.social);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => ctx.state.units.map.clear(),
            Event::UseHabbicon { room_index, habbicon_id } => {
                let now = ctx.time() * 1000.0;
                let state = &mut *ctx.state;
                if !state.habbicons.enabled || room_index < 0 || habbicon_id <= 0 || state.room.is_none() {
                    return;
                }
                let name = state.habbicons.library.name_key(habbicon_id);
                if let Some(unit) = state.units.map.get_mut(&room_index) {
                    unit.habbicon.trigger(habbicon_id, now, name);
                }
            }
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
                if ctx.state.spectator.is_watching() {
                    return;
                }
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

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now_ms = ctx.time() * 1000.0;
        if !placing_unit(ctx.state.placing) {
            ctx.state.placing_unit = None;
        }
        moving::sync(ctx.state);
        for u in ctx.state.units.map.values_mut() {
            u.motion.update(now_ms as i64);
            u.effect.tick(now_ms);
            u.carry.take_if(|c| c.is_over(now_ms));
            u.habbicon.tick(now_ms);
            if let Some(pet) = &mut u.pet {
                pet.object.update(now_ms);
            }
        }
        let state = &mut *ctx.state;
        let context = overhead::Context {
            scale: state.room.as_ref().map_or(64, |v| v.geometry.scale() as i32),
            me: state.me.as_ref().map_or(-1, |m| m.id),
            muted_bubbles: state.boot.as_ref().and_then(|b| b.gamedata.variables.get(MUTED_BUBBLES)).is_some_and(|v| v == "true" || v == "1"),
            guides: self.guides,
        };
        let social = &state.social;
        overhead::frame(&mut state.units, &context, |id| social.is_ignored(id), now_ms);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref().filter(|v| v.is_ready()), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        if self.placeholder.is_empty() {
            self.placeholder = parse_figure(render::PLACEHOLDER_FIGURE);
        }
        for u in state.units.map.values().filter(|u| u.effect.id > 0 && u.pet.is_none()) {
            self.effects.load(&boot.content.avatar, &boot.gamedata, &mut state.assets, u.effect.id);
        }
        let mut bubble = habbicon::Bubble {
            library: &mut state.habbicons.library,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
            small: (view.geometry.scale() as i32) < SMALL_SCALE_LIMIT,
        };
        for u in state.units.map.values_mut().filter(|u| u.habbicon.current.is_some()) {
            let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            bubble.painter.set_light(state.cinematic.light(Target::Unit(u.info.index), [sx, sy]));
            let body = u.body + u.habbicon.spin_offset(time_ms);
            let stack_target = state.stacked_additions.above_variable_fx(u.info.index);
            bubble.paint(&mut u.habbicon, body, u.posture.as_deref(), at, depth, stack_target, time_ms);
        }
        bubble.painter.set_light(0);
        let mut additions = additions::AdditionPainter {
            assets: &mut state.assets,
            library: &boot.content.avatar.render_lib,
            painter: &mut frame.painter,
        };
        overhead::paint(&state.units, view, center, &state.cinematic, &mut additions);
        let mut bubble = experience::Bubble {
            painter: &mut frame.painter,
            text: &mut state.text,
            assets: &mut state.assets,
            compositions: &mut state.compositions,
            ui: &boot.content.ui,
            white: state.screen.white,
            scratch: &mut self.scratch,
        };
        experience::paint_all(&mut state.units, view, center, &state.cinematic, time_ms, &mut bubble);
        let mut painter = render::AvatarPainter {
            painting: render::Painting {
                effects: self.effects.effects(&boot.content.avatar),
                content: &boot.content.avatar,
                gamedata: &boot.gamedata,
                assets: &mut state.assets,
                placeholder: &self.placeholder,
            },
            painter: &mut frame.painter,
            scale: if (view.geometry.scale() as i32) < SMALL_SCALE_LIMIT { Scale::Small } else { Scale::Large },
            compositions: &mut state.compositions,
            glow: &mut self.glow,
            image: &mut self.image,
            wired: Default::default(),
            holder: false,
            chooser: state.chooser,
        };
        let scale = view.geometry.scale() as i32;
        let Units { map, moving } = &mut state.units;
        for u in map.values_mut() {
            let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            painter.painter.set_light(state.cinematic.light(Target::Unit(u.info.index), [sx, sy]));
            painter.painter.set_owner(Some(crate::scene::painter::Owner::Object(Target::Unit(u.info.index))));
            let mut wired = state.wired_effects.look(EffectTarget::Unit(u.info.index)).unwrap_or_default();
            if let Some(moving) = moving {
                wired.alpha_multiplier *= moving.alpha_of(u.info.index);
            }
            u.bounds = match &mut u.pet {
                Some(pet) => PetPainter {
                    gamedata: painter.painting.gamedata,
                    assets: painter.painting.assets,
                    painter: painter.painter,
                    compositions: painter.compositions,
                    glow: painter.glow,
                    scale,
                    key: &mut self.pet_key,
                    holder: state.holder_highlights.users.contains(&u.info.index),
                    chooser: state.chooser,
                }
                .paint(pet, u.info.index, at, depth, time_ms, wired),
                None => {
                    painter.wired = wired;
                    painter.holder = state.holder_highlights.users.contains(&u.info.index);
                    let bounds = painter.paint(&mut self.composer, u, at, depth, time_ms);
                    if let Some(painted) = state.capture.recording() {
                        painted.avatars.push(render::painted(u, at, depth, &wired));
                    }
                    bounds
                }
            };
            if let Some(stack) = state.stacked_additions.variable_fx_bounds(u.info.index) {
                let stack = render::SpriteBounds { left: stack.left, top: stack.top, right: stack.right, bottom: stack.bottom };
                u.bounds = Some(u.bounds.map_or(stack, |b| b.union(stack)));
            }
        }
        painter.painter.set_light(0);
        painter.painter.set_owner(None);
        let placing = state.placing_unit.as_ref().filter(|_| placing_unit(state.placing));
        let Some(unit) = self.preview.sync(placing) else { return };
        if moving.is_some_and(|m| m.is_valid()) {
            return;
        }
        let tile = state
            .hover_tile
            .filter(|_| moving.is_none())
            .and_then(|(x, y)| view.room_tile_height(x, y).map(|h| DVec3::new(x as f64, y as f64, h)))
            .and_then(|t| view.screen(t).map(|s| (t, s)));
        let (at, depth, alpha, list_start) = match tile {
            Some((t, (sx, sy, depth))) => {
                unit.motion = MovingObject::at(t);
                ([sx as f32 + center[0], sy as f32 + center[1]], depth, placing::PREVIEW_ALPHA, None)
            }
            None => {
                self.icon.clear();
                painter.painter = &mut self.icon;
                ([0.0, 0.0], 0.0, 1.0, Some(frame.overlay.quads.len()))
            }
        };
        let wired = WiredLook { alpha_multiplier: alpha, click_through: true, ..WiredLook::default() };
        let bounds = match &mut unit.pet {
            Some(pet) => PetPainter {
                gamedata: painter.painting.gamedata,
                assets: painter.painting.assets,
                painter: painter.painter,
                compositions: painter.compositions,
                glow: painter.glow,
                scale,
                key: &mut self.pet_key,
                holder: false,
                chooser: Default::default(),
            }
            .paint(pet, placing::PREVIEW_INDEX, at, depth, time_ms, wired),
            None => {
                painter.wired = wired;
                painter.paint(&mut self.composer, unit, at, depth, time_ms)
            }
        };
        if let (Some(start), Some(b)) = (list_start, bounds) {
            self.icon.finish(&mut frame.overlay, [0.0, 0.0], 1.0, None);
            let mouse = [state.ui.mouse.0 as f32, state.ui.mouse.1 as f32];
            let shift = [(mouse[0] - ((b.left + b.right) / 2) as f32).round(), (mouse[1] - ((b.top + b.bottom) / 2) as f32).round()];
            for q in &mut frame.overlay.quads[start..] {
                q.origin = [q.origin[0] + shift[0], q.origin[1] + shift[1]];
            }
        }
    }
}

fn placing_unit(placing: Option<crate::host::Placement>) -> bool {
    use crate::host::Placement;
    matches!(placing, Some(Placement::Pet(_) | Placement::Bot(_) | Placement::MoveUnit(_)))
}
