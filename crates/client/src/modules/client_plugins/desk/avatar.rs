use plugins::api::AvatarHost;
use plugins::objects::{Effect, HandItem, Tile};
use plugins::room::{Direction, Pose, Spot};
use proto::messages::{PassCarryItem, PassCarryItemToPet, UnitKind};

use super::Desk;
use super::things::numbered_texts;
use crate::engine::pick::Target;
use crate::host::Event;
use crate::modules::client_plugins::people::{EFFECT_NAME, HAND_ITEM_NAME};
use crate::modules::game_avatar::{POSTURE_WALK, Unit, own_unit};
use crate::modules::game_room::click::Touched;

pub fn tile_of(unit: &Unit) -> Tile {
    let at = unit.motion.position();
    Tile { x: at.x.round() as i32, y: at.y.round() as i32 }
}

pub fn pose_named(posture: &str) -> Pose {
    match posture {
        "std" | "" => Pose::Stand,
        POSTURE_WALK => Pose::Walk,
        "sit" => Pose::Sit,
        "lay" => Pose::Lie,
        _ => Pose::Other,
    }
}

pub fn pose_of(unit: &Unit) -> Pose {
    let posture = unit.pet.as_ref().map(|pet| &*pet.object.posture).or(unit.posture.as_deref());
    pose_named(posture.unwrap_or_default())
}

impl AvatarHost for Desk<'_, '_> {
    fn give_hand_item(&mut self, index: i32) {
        let state = &*self.ctx.state;
        if own_unit(state).and_then(|me| state.units.get(me)?.carry).is_none() {
            return;
        }
        let Some(info) = self.ctx.state.units.get(index).map(|unit| &unit.info) else { return };
        let id = info.web_id;
        match info.kind {
            UnitKind::User if self.allowed(id).is_some() => self.ctx.post(&PassCarryItem(id)),
            UnitKind::Pet => self.ctx.post(&PassCarryItemToPet(id)),
            _ => {}
        }
    }

    fn hand_items(&mut self) -> Vec<HandItem> {
        numbered_texts(self.ctx.state, HAND_ITEM_NAME).into_iter().map(|(number, name)| HandItem { number, name }).collect()
    }

    fn effects(&mut self) -> Vec<Effect> {
        numbered_texts(self.ctx.state, EFFECT_NAME).into_iter().map(|(number, name)| Effect { number, name }).collect()
    }

    fn spot(&mut self, index: i32) -> Option<Spot> {
        let unit = self.ctx.state.units.get(index)?;
        let at = unit.motion.position();
        Some(Spot { tile: tile_of(unit), height: at.z as f32, direction: Direction::of_degrees(unit.body), pose: pose_of(unit) })
    }

    fn click(&mut self, index: i32) {
        if self.can_touch(Target::Unit(index)) {
            self.ctx.emit(Event::Touch(Touched::Object(Target::Unit(index))));
        }
    }
}
