use std::hash::{Hash, Hasher};

use proto::messages::{Chat, UnitKind};
use proto::wire::{Reader, WireResult};

use super::actions::{GuideStatus, words};
use super::additions::{AdditionPainter, Avatar, Model, Posture, body_angle};
use super::{Unit, Units};
use crate::engine::pick::Target;
use crate::scene::painter::Owner;
use crate::wired::cinematic::Cinematic;

const NOTIFICATION_STYLE: i32 = 34;
const NOTIFICATION_STYLES: std::ops::Range<i32> = 200..300;
const NO_USER: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guides {
    guide: i32,
    requester: i32,
}

impl Default for Guides {
    fn default() -> Self {
        Self { guide: NO_USER, requester: NO_USER }
    }
}

impl Guides {
    pub fn started(&mut self, r: &mut Reader) -> WireResult<()> {
        let requester = r.int()?;
        r.str()?;
        r.str()?;
        let guide = r.int()?;
        *self = Self { guide, requester };
        Ok(())
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn status(&self, unit: &Unit, me: i32) -> GuideStatus {
        if unit.info.kind != UnitKind::User {
            return GuideStatus::None;
        }
        let id = unit.info.web_id;
        if id == self.guide && self.requester == me {
            GuideStatus::Guide
        } else if id == self.requester && self.guide == me {
            GuideStatus::Requester
        } else {
            GuideStatus::None
        }
    }
}

pub fn chat(units: &mut Units, own: Option<i32>, whisper: bool, m: &Chat, now: f64) {
    let notification = m.style == NOTIFICATION_STYLE || NOTIFICATION_STYLES.contains(&m.style);
    if m.index < 0 || notification || (whisper && own == Some(m.index)) {
        return;
    }
    if let Some(u) = units.map.get_mut(&m.index) {
        u.actions.set_gesture(m.gesture, now);
        u.actions.talk(words(&m.text), now);
    }
}

pub fn leading_int(value: &str) -> i32 {
    let trimmed = value.trim_start();
    let (sign, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (-1, &trimmed[1..]),
        Some(b'+') => (1, &trimmed[1..]),
        _ => (1, trimmed),
    };
    let end = digits.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i64>().map_or(0, |n| (sign * n).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

pub struct Context {
    pub scale: i32,
    pub me: i32,
    pub muted_bubbles: bool,
    pub guides: Guides,
}

fn model_key(u: &Unit, model: &Model, avatar: Avatar, spin: i32, now: f64) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    u.posture.hash(&mut h);
    u.head.hash(&mut h);
    u.can_stand_up.hash(&mut h);
    u.base_y.to_bits().hash(&mut h);
    u.dance.hash(&mut h);
    u.effect.id.hash(&mut h);
    u.carry.map(|c| (c.item, c.in_use(now))).hash(&mut h);
    u.flat_control.hash(&mut h);
    u.info.figure.hash(&mut h);
    u.habbicon.current.map(|c| (c.id, c.start_ms.to_bits())).hash(&mut h);
    spin.hash(&mut h);
    (u.actions.gesture, u.actions.sign, u.actions.talking, u.actions.blinking).hash(&mut h);
    model.hash(&mut h);
    avatar.scale.hash(&mut h);
    h.finish()
}

pub fn frame(units: &mut Units, context: &Context, is_muted: impl Fn(i32) -> bool, now: f64) {
    for u in units.map.values_mut() {
        u.actions.tick(now);
        if u.pet.is_some() {
            continue;
        }
        let model = Model {
            sleeping: u.actions.sleeping,
            muted: context.muted_bubbles && is_muted(u.info.web_id),
            typing: u.actions.typing,
            guide: context.guides.status(u, context.me),
            number: u.actions.number,
            expression: u.actions.expression,
        };
        let spin = u.habbicon.spin_offset(now);
        let avatar = Avatar { posture: Posture::of(u.posture.as_deref()), angle: body_angle(u.body + spin), scale: context.scale };
        let key = model_key(u, &model, avatar, spin, now);
        u.additions.frame(model, key, avatar, now);
    }
}

pub fn paint(units: &Units, view: &crate::modules::game_room::RoomView, center: [f32; 2], cinematic: &Cinematic, out: &mut AdditionPainter) {
    for u in units.map.values().filter(|u| u.pet.is_none()) {
        let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
        out.painter.set_light(cinematic.light(Target::Unit(u.info.index), [sx, sy]));
        out.painter.set_owner(Some(Owner::Object(Target::Unit(u.info.index))));
        out.paint(&u.additions, [sx as f32 + center[0], sy as f32 + center[1]], depth);
    }
    out.painter.set_light(0);
    out.painter.set_owner(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_parameters_parse_like_parse_int() {
        assert_eq!((leading_int("14"), leading_int(" 7x"), leading_int("abc"), leading_int("-1")), (14, 7, 0, -1));
    }
}
