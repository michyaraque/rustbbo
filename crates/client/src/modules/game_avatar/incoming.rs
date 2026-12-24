use avatar::figure::parse_figure;
use glam::DVec3;
use proto::messages::{
    BlockUpdate, Chat, FavoriteMembershipUpdate, PetExperience, PetFigureUpdate, PetLevelUpdate, PetStatusUpdate, PostureUpdate,
    SlideObjectBundle, WornCollectibles, parse_statuses, parse_units, parse_wired_movements,
};
use proto::wire::{Reader, WireResult};
use room::motion::Move;

use super::ahead::Heard;
use super::movements::{roller_slide, wired_movements};
use super::overhead::{self, leading_int};
use super::{Avatars, POSTURE_DEFAULT, Unit, Units, carry, own_unit};
use crate::host::Ctx;
use crate::modules::game_room::RoomView;
use crate::wired::effects::{EffectTarget, WiredEffects};

const MAX_FLAT_CONTROL: i32 = 5;

fn flat_control(actions: &[(String, String)]) -> i32 {
    actions
        .iter()
        .find(|(k, _)| k == "flatctrl")
        .and_then(|(_, v)| v.parse::<i32>().ok())
        .filter(|v| (0..=MAX_FLAT_CONTROL).contains(v))
        .unwrap_or(0)
}

impl Avatars {
    pub(super) fn packet_received(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        if name == "SlideObjectBundle" {
            if let (Ok(m), Some(view)) = (SlideObjectBundle::parse(r), state.room.as_ref()) {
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
                if let Ok(m) = Chat::parse(r) {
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
        if let Err(e) = state.units.handle(name, r, now_ms, &mut state.wired_effects, state.room.as_ref()) {
            log::warn!("{name}: {e}");
        }
        if name == "Users" {
            state.units.mark_blocked(&state.social);
        }
    }
}

impl Units {
    pub(super) fn handle(
        &mut self,
        name: &str,
        r: &mut Reader,
        now_ms: f64,
        effects: &mut WiredEffects,
        view: Option<&RoomView>,
    ) -> WireResult<()> {
        let on_floor = |place: DVec3| view.map_or(place, |view| view.fixed_user_location(place));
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
                    let mut unit = Unit::new(info, now_ms);
                    unit.motion.set_location(on_floor(unit.motion.position()));
                    self.insert(index, unit);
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
                    let heard = u.hear(on_floor(here), target.map(on_floor), now_ms);
                    if heard == Heard::New && !s.keeps_place {
                        let step = Move { curve: s.target.map(|_| f64::from(s.jumping_power)), ..Move::to(target.map(on_floor)) };
                        u.follow_the_hotel(on_floor(here), step, now_ms);
                    }
                    u.can_stand_up = s.sit_can_stand_up;
                    u.flat_control = flat_control(&s.actions);
                    if let Some(sign) = s.actions.iter().find(|(k, _)| k == "sign").map(|(_, v)| leading_int(v)) {
                        u.actions.set_sign(sign, now_ms);
                    }
                    if heard == Heard::Known {
                        continue;
                    }
                    if let Some(pet) = &mut u.pet {
                        pet.apply_status(&s, now_ms);
                    }
                    u.base_y = lift;
                    (u.body, u.head) = (s.body, s.head);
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
