use avatar::compose::GameAction;
use glam::DVec3;
use proto::messages::{RoomUnit, UnitKind};
use snowwar::{Human, Posture, TILE_WIDTH};

use crate::modules::game_avatar::game::GameLook;
use crate::modules::game_avatar::{Unit, Units};
use crate::modules::game_snowwar::Match;
use crate::modules::game_snowwar::slots::team_outfit;
use proto::messages::games::GameMode;

const RED_TEAM_EFFECT: u32 = 95;
const BLUE_TEAM_EFFECT: u32 = 96;
const CROSSHAIR_EFFECT: u32 = 98;
const FIRST_TEAM: i32 = 1;

#[derive(Default)]
pub struct People;

pub fn location(human: &Human) -> DVec3 {
    DVec3::new(human.location.x as f64 / TILE_WIDTH as f64, human.location.y as f64 / TILE_WIDTH as f64, 0.0)
}

fn action(human: &Human) -> Option<GameAction> {
    match human.posture() {
        Posture::Stand => None,
        Posture::Run => Some(GameAction::Run),
        Posture::Throw => Some(GameAction::Throw),
        Posture::Pick => Some(GameAction::Pick),
        Posture::DieBack if human.is_defeated_bot() => Some(GameAction::Defeat),
        Posture::DieBack => Some(GameAction::Fall),
    }
}

fn unit(human: &Human, now_ms: f64) -> Unit {
    let info = RoomUnit {
        web_id: human.user_id,
        name: human.name.clone(),
        motto: human.mission.clone(),
        figure: human.figure.clone(),
        index: human.id,
        x: 0,
        y: 0,
        z: 0.0,
        direction: human.direction.degrees(),
        kind: UnitKind::User,
        sex: human.gender.clone(),
        group_id: 0,
        group_name: String::new(),
        achievement_score: 0,
        moderator: false,
        collectibles: Default::default(),
        badges_rank: -1,
        room_group_role: 0,
        pet: None,
        rentable: None,
    };
    let mut unit = Unit::new(info, now_ms);
    unit.figure = team_outfit(&human.figure, human.team);
    unit.game = Some(GameLook::default());
    unit
}

fn is_rival(own: &Human, other: &Human, mode: GameMode) -> bool {
    own.id != other.id && (own.team != other.team || (mode == GameMode::DeathMatch && !other.is_ghost()))
}

fn effect(own: Option<&Human>, human: &Human, mode: GameMode, hovered: Option<i32>) -> Option<u32> {
    let own = own?;
    if own.id == human.id {
        return Some(if own.team == FIRST_TEAM { BLUE_TEAM_EFFECT } else { RED_TEAM_EFFECT });
    }
    if !is_rival(own, human, mode) {
        return None;
    }
    let is_aimed = hovered == Some(human.id) && !human.is_invincible() && !human.is_stunned();
    Some(if is_aimed { CROSSHAIR_EFFECT } else { 0 })
}

impl People {
    pub fn follow(&mut self, units: &mut Units, playing: &Match, hovered: Option<i32>, now_ms: f64) {
        let stage = playing.game.stage();
        units.map.retain(|id, _| stage.human(*id).is_some());
        let own = playing.own_human();
        for human in stage.humans() {
            if !units.map.contains_key(&human.id) {
                units.insert(human.id, unit(human, now_ms));
            }
            let Some(unit) = units.map.get_mut(&human.id) else { continue };
            unit.motion.set_location(location(human));
            unit.body = human.direction.degrees();
            unit.head = unit.body;
            if let Some(game) = &mut unit.game {
                *game = GameLook { action: action(human), is_invincible: human.is_invincible() };
            }
            if let Some(effect) = effect(own, human, stage.mode, hovered) {
                unit.effect.update(effect, 0, now_ms);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::games::GameLevel;
    use snowwar::{Game, GhostMode};

    use super::*;

    #[test]
    fn nobody_is_drawn_before_the_match_has_players() {
        let level = GameLevel { width: 2, height: 1, height_map: "00".into(), fuse_objects: Vec::new() };
        let game = Game::new(&level, GameMode::Teams, 2, 1, GhostMode::Disabled);
        assert!(game.own_human().is_none() && game.stage().humans().next().is_none());
    }
}
