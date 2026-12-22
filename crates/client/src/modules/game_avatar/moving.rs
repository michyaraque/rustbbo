use assets::furni::rotate_direction;
use glam::DVec3;
use proto::messages::{MoveEntityInFlat, MovePet, RemoveBotFromFlat, RemovePetFromFlat, UnitKind};

use super::pet::MONSTERPLANT;
use super::{Unit, Units};
use crate::host::{Ctx, Placement, PlacingUnit, State};
use crate::imaging::pet_image::KEY_PREFIX;
use crate::modules::game_room::RoomView;

const BOT_DIRECTIONS: [i32; 8] = [0, 45, 90, 135, 180, 225, 270, 315];
const DEGREES_PER_DIRECTION: i32 = 45;
const TILE: (i32, i32) = (1, 1);
const MOVING_ALPHA: f64 = 0.5;
const HIDDEN_ALPHA: f64 = 0.0;
const MODERATOR: i32 = 5;
const ROOM_CONTROLLER: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Movable {
    Bot,
    Plant,
}

impl Movable {
    fn of(unit: &Unit) -> Option<Self> {
        match unit.info.kind {
            UnitKind::RentableBot => Some(Self::Bot),
            UnitKind::Pet if unit.pet.as_ref()?.object.figure.type_id == Some(MONSTERPLANT) => Some(Self::Plant),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitMove {
    index: i32,
    origin: DVec3,
    valid: bool,
    applied: Option<Option<(i32, i32)>>,
}

fn tile_of(location: DVec3) -> (i32, i32) {
    (location.x.trunc() as i32, location.y.trunc() as i32)
}

impl UnitMove {
    fn start(index: i32, origin: DVec3) -> Self {
        Self { index, origin, valid: true, applied: None }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn alpha_of(&self, index: i32) -> f64 {
        match index == self.index {
            false => 1.0,
            true if self.valid => MOVING_ALPHA,
            true => HIDDEN_ALPHA,
        }
    }

    fn target(&self, view: &RoomView, hover: Option<(i32, i32)>) -> Option<DVec3> {
        let tile = hover?;
        let origin = tile_of(self.origin);
        if tile == origin {
            return Some(self.origin);
        }
        view.validate_location(tile, TILE, origin, TILE, false)
            .then(|| DVec3::new(f64::from(tile.0), f64::from(tile.1), view.tile_height(tile.0, tile.1)))
    }
}

pub fn sync(state: &mut State) {
    let wanted = match state.placing {
        Some(Placement::MoveUnit(index)) => Some(index),
        _ => None,
    };
    let Units { map, moving, .. } = &mut state.units;
    if moving.map(|m| m.index) != wanted {
        if let Some(m) = moving.take()
            && let Some(unit) = map.get_mut(&m.index)
        {
            unit.motion.set_location(m.origin);
        }
        *moving = wanted.and_then(|index| map.get(&index).map(|unit| UnitMove::start(index, unit.motion.position())));
    }
    let Some(m) = moving.as_mut() else {
        if wanted.is_some() {
            state.placing = None;
        }
        return;
    };
    let Some(unit) = map.get_mut(&m.index) else {
        *moving = None;
        state.placing = None;
        return;
    };
    let hover = state.hover_tile;
    if m.applied == Some(hover) || state.ui.covers(state.ui.mouse.0, state.ui.mouse.1) {
        return;
    }
    let Some(view) = state.room.as_ref() else { return };
    let target = m.target(view, hover);
    m.applied = Some(hover);
    m.valid = target.is_some();
    unit.motion.set_location(target.unwrap_or(m.origin));
}

pub fn is_movable(state: &State, index: i32) -> bool {
    state.units.get(index).and_then(Movable::of).is_some()
}

pub fn can_manipulate(state: &State) -> bool {
    let staff = state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR);
    staff || state.controller_level() >= ROOM_CONTROLLER || state.has_free_furni_movements()
}

pub fn start_move(ctx: &mut Ctx, index: i32) {
    let Some(unit) = ctx.state.units.get(index).filter(|_| ctx.state.may_modify_objects()) else { return };
    if Movable::of(unit).is_none() {
        return;
    }
    ctx.state.placing_unit = Some(PlacingUnit {
        kind: unit.info.kind,
        figure: unit.info.figure.clone(),
        posture: unit.pet.as_ref().map(|pet| pet.object.posture.clone()),
    });
    ctx.state.placing = Some(Placement::MoveUnit(index));
}

fn send_move(ctx: &mut Ctx, index: i32, direction: i32) {
    let Some(unit) = ctx.state.units.get(index) else { return };
    let (x, y) = tile_of(unit.motion.position());
    let direction = direction.rem_euclid(360) / DEGREES_PER_DIRECTION;
    match Movable::of(unit) {
        Some(Movable::Bot) => ctx.post(&MoveEntityInFlat { room_index: index, x, y, direction }),
        Some(Movable::Plant) => {
            let pet_id = unit.info.web_id;
            ctx.post(&MovePet { pet_id, x, y, direction });
        }
        None => {}
    }
}

pub fn confirm_move(ctx: &mut Ctx) {
    ctx.state.placing = None;
    let Some(m) = ctx.state.units.moving.take() else { return };
    let Some(direction) = ctx.state.units.get(m.index).map(|unit| unit.body) else { return };
    if ctx.state.may_modify_objects() {
        send_move(ctx, m.index, direction);
    }
}

fn directions(state: &State, unit: &Unit) -> Option<Vec<i32>> {
    if Movable::of(unit)? == Movable::Bot {
        return Some(BOT_DIRECTIONS.to_vec());
    }
    let gamedata = &state.boot.as_ref()?.gamedata;
    let name = gamedata.pets.name(MONSTERPLANT)?;
    let model = state.assets.peek(&format!("{KEY_PREFIX}{name}"))?.library.furni.as_ref()?;
    let mut allowed: Vec<i32> = model.directions.iter().map(|&direction| i32::from(direction)).collect();
    allowed.sort_unstable();
    Some(allowed)
}

pub fn rotate(ctx: &mut Ctx, index: i32) {
    if !ctx.state.may_modify_objects() {
        return;
    }
    let Some(unit) = ctx.state.units.get(index) else { return };
    let Some(allowed) = directions(ctx.state, unit) else { return };
    let direction = rotate_direction(&allowed, unit.body, true);
    send_move(ctx, index, direction);
}

pub fn pick_up(ctx: &mut Ctx, index: i32) {
    let Some(unit) = ctx.state.units.get(index).filter(|_| ctx.state.may_modify_objects()) else { return };
    let id = unit.info.web_id;
    match Movable::of(unit) {
        Some(Movable::Bot) => ctx.post(&RemoveBotFromFlat(id)),
        Some(Movable::Plant) => ctx.post(&RemovePetFromFlat(id)),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_unit_is_half_transparent_and_hidden_off_the_floor() {
        let mut moved = UnitMove::start(4, DVec3::new(2.0, 3.0, 0.0));
        assert_eq!((moved.alpha_of(4), moved.alpha_of(5)), (MOVING_ALPHA, 1.0));
        moved.valid = false;
        assert_eq!(moved.alpha_of(4), HIDDEN_ALPHA);
    }

    #[test]
    fn bots_turn_an_eighth_at_a_time() {
        assert_eq!(rotate_direction(&BOT_DIRECTIONS, 90, true), 135);
        assert_eq!(rotate_direction(&BOT_DIRECTIONS, 315, true), 0);
        assert_eq!(tile_of(DVec3::new(4.0, 7.9, 1.0)), (4, 7));
    }
}
