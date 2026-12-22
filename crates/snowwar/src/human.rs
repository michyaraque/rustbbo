use crate::direction::{Direction8, Direction360};
use crate::event::Effect;
use crate::ghost::GhostTrail;
use crate::grid::{Grid, Occupant, Tile, TilePosition, ghost_id_of};
use crate::location::Location;
use crate::stage::{HumanRef, ObjectRef};
use proto::messages::games::HumanData;

pub const MAXIMUM_SNOWBALLS: i32 = 5;
const MOVE_STEP: i64 = 534;
const FULL_HIT_POINTS: i32 = 5;
const SNOWBALL_CREATE_SUBTURNS: i32 = 20;
const STUN_SUBTURNS: i32 = 100;
const INVINCIBLE_SUBTURNS: i32 = 60;
const THROW_SUBTURNS: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityState {
    Normal,
    MakingSnowball,
    Stunned,
    Invincible,
    Other(i32),
}

impl ActivityState {
    fn from_wire(value: i32) -> Self {
        match value {
            0 => Self::Normal,
            1 => Self::MakingSnowball,
            2 => Self::Stunned,
            3 => Self::Invincible,
            other => Self::Other(other),
        }
    }

    pub(crate) fn to_wire(self) -> i32 {
        match self {
            Self::Normal => 0,
            Self::MakingSnowball => 1,
            Self::Stunned => 2,
            Self::Invincible => 3,
            Self::Other(other) => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Stand,
    Run,
    Throw,
    Pick,
    DieBack,
}

#[derive(Debug, Clone)]
pub struct Human {
    pub id: i32,
    pub user_id: i32,
    pub name: String,
    pub mission: String,
    pub figure: String,
    pub gender: String,
    pub team: i32,
    pub location: Location,
    pub direction: Direction8,
    pub hit_points: i32,
    pub snowballs: i32,
    pub score: i32,
    pub activity: ActivityState,
    pub activity_timer: i32,
    pub is_moving: bool,
    pub(crate) bot: i32,
    pub(crate) is_ghost: bool,
    pub(crate) active: bool,
    pub(crate) tile: TilePosition,
    pub(crate) next_tile: Option<TilePosition>,
    pub(crate) move_target: Location,
    pub(crate) throw_timer: i32,
    pub(crate) pick_timer: i32,
    pub(crate) trail: GhostTrail,
}

impl Human {
    pub(crate) const RADIUS: i64 = 1600;
    pub(crate) const HEIGHT: i64 = 5000;

    pub(crate) fn enter(data: HumanData, this: HumanRef, grid: &mut Grid) -> Option<Self> {
        let variables = data.variables;
        let tile = TilePosition { x: variables.tile_x, y: variables.tile_y };
        let next = TilePosition { x: variables.next_tile_x, y: variables.next_tile_y };
        let mut human = Self {
            id: variables.id,
            user_id: variables.user_id,
            name: data.name,
            mission: data.mission,
            figure: data.figure,
            gender: data.gender,
            team: variables.team,
            location: Location::flat(variables.x, variables.y),
            direction: Direction8::from_index(variables.body_direction).unwrap_or(Direction8::SouthEast),
            hit_points: variables.hit_points,
            snowballs: variables.snowballs,
            score: variables.score,
            activity: ActivityState::from_wire(variables.activity_state),
            activity_timer: variables.activity_timer,
            is_moving: false,
            bot: variables.bot,
            is_ghost: false,
            active: true,
            tile,
            next_tile: None,
            move_target: Location::flat(variables.move_target_x, variables.move_target_y),
            throw_timer: 0,
            pick_timer: 0,
            trail: GhostTrail::default(),
        };
        let current = grid.tile_mut(tile)?;
        if human.is_defeated_bot() {
            return Some(human);
        }
        current.occupy(human.occupant(this));
        if next != tile {
            human.is_moving = true;
            if let Some(next_tile) = grid.tile_mut(next) {
                next_tile.occupy(human.occupant(this));
                human.next_tile = Some(next);
            }
            if let Some(current) = grid.tile_mut(tile) {
                current.remove_human();
            }
        }
        Some(human)
    }

    pub(crate) fn ghost_of(&self) -> Self {
        Self { id: ghost_id_of(self.id), is_ghost: true, active: true, trail: GhostTrail::default(), ..self.clone() }
    }

    pub(crate) fn follow(&mut self, own: &Self) {
        self.pick_timer = 0;
        self.location = own.location;
        self.tile = own.tile;
        self.next_tile = own.next_tile;
        self.move_target = own.move_target;
        self.direction = own.direction;
        self.hit_points = own.hit_points;
        self.snowballs = own.snowballs;
        self.bot = own.bot;
        self.activity = own.activity;
        self.activity_timer = own.activity_timer;
        self.score = own.score;
        self.team = own.team;
        self.user_id = own.user_id;
    }

    fn occupant(&self, this: HumanRef) -> Occupant {
        Occupant { object: ObjectRef::Human(this), id: self.id }
    }

    pub fn is_ghost(&self) -> bool {
        self.is_ghost
    }

    pub fn is_bot(&self) -> bool {
        self.bot != 0
    }

    pub fn is_defeated_bot(&self) -> bool {
        self.is_bot() && self.hit_points == 0
    }

    pub fn is_stunned(&self) -> bool {
        self.activity == ActivityState::Stunned
    }

    pub fn is_invincible(&self) -> bool {
        self.activity == ActivityState::Invincible
    }

    pub fn ghost_id(&self) -> i32 {
        ghost_id_of(self.id)
    }

    pub fn posture(&self) -> Posture {
        match self.activity {
            _ if self.is_defeated_bot() => Posture::DieBack,
            _ if self.throw_timer > 0 => Posture::Throw,
            ActivityState::Stunned => Posture::DieBack,
            ActivityState::MakingSnowball => Posture::Pick,
            _ if self.is_moving => Posture::Run,
            _ if self.pick_timer > 0 => Posture::Pick,
            _ => Posture::Stand,
        }
    }

    pub fn can_move(&self) -> bool {
        matches!(self.activity, ActivityState::Normal | ActivityState::Invincible)
    }

    pub fn can_throw_snowballs(&self) -> bool {
        self.snowballs > 0 && self.throw_timer < 1 && self.can_move()
    }

    pub fn can_make_snowballs(&self) -> bool {
        self.can_move() && (self.snowballs < MAXIMUM_SNOWBALLS || self.is_ghost)
    }

    pub(crate) fn has_room_for_snowballs(&self) -> bool {
        MAXIMUM_SNOWBALLS - self.snowballs > 0
    }

    pub(crate) fn can_be_hit(&self) -> bool {
        !self.is_ghost && !self.is_stunned() && !self.is_invincible()
    }

    pub(crate) fn leave_tiles(&mut self, this: HumanRef, grid: &mut Grid) {
        self.pick_timer = 0;
        for position in [Some(self.tile), self.next_tile].into_iter().flatten() {
            if let Some(tile) = grid.tile_mut(position)
                && tile.occupant.is_some_and(|occupant| occupant.object == ObjectRef::Human(this))
            {
                tile.occupant = None;
            }
        }
        self.is_moving = false;
    }

    pub(crate) fn subturn(&mut self, this: HumanRef, grid: &mut Grid, effects: &mut Vec<Effect>) {
        self.pick_timer = countdown(self.pick_timer);
        if self.activity_timer == 1 {
            self.finish_activity(effects);
        }
        self.activity_timer = countdown(self.activity_timer);
        self.throw_timer = countdown(self.throw_timer);
        if !self.can_move() {
            self.is_moving = false;
        } else if let Some(next) = self.next_tile {
            self.step_towards(next);
        } else if self.tile.contains(self.move_target) {
            self.is_moving = false;
        } else {
            self.choose_next_tile(this, grid);
        }
    }

    fn finish_activity(&mut self, effects: &mut Vec<Effect>) {
        match self.activity {
            ActivityState::Stunned if self.is_defeated_bot() => return,
            ActivityState::Stunned => {
                self.hit_points = FULL_HIT_POINTS;
                self.activity = ActivityState::Invincible;
                self.activity_timer = INVINCIBLE_SUBTURNS;
                return;
            }
            ActivityState::MakingSnowball => self.snowballs += 1,
            _ => {}
        }
        self.activity = ActivityState::Normal;
        effects.push(Effect::SnowballWaitOver { human: self.id });
    }

    fn may_enter(&self, tile: &Tile) -> bool {
        if self.is_ghost { tile.is_free_for_ghost(self.id) } else { tile.is_free() }
    }

    fn choose_next_tile(&mut self, this: HumanRef, grid: &mut Grid) {
        let center = self.tile.location();
        let wanted = Direction360::from_components(self.move_target.x - center.x, self.move_target.y - center.y).direction8();
        let straight = self.tile.neighbour(wanted);
        let is_blocked = grid.tile(straight).is_some_and(|tile| !self.may_enter(tile));
        if is_blocked && self.move_target == straight.location() {
            self.stop();
            return;
        }
        let mut free = [wanted, wanted.rotated(-1), wanted.rotated(1)]
            .into_iter()
            .filter(|direction| grid.tile(self.tile.neighbour(*direction)).is_some_and(|tile| self.may_enter(tile)));
        let Some(direction) = free.next() else {
            self.is_moving = false;
            return;
        };
        let next = self.tile.neighbour(direction);
        if !self.is_ghost {
            if let Some(tile) = grid.tile_mut(self.tile) {
                tile.remove_human();
            }
            if let Some(tile) = grid.tile_mut(next) {
                tile.occupy(self.occupant(this));
            }
        }
        self.direction = direction;
        self.next_tile = Some(next);
        self.step_towards(next);
    }

    fn step_towards(&mut self, next: TilePosition) {
        self.pick_timer = 0;
        let target = next.location();
        self.location.x = stepped(self.location.x, target.x);
        self.location.y = stepped(self.location.y, target.y);
        if self.location.distance_to(target) < MOVE_STEP / 2 {
            self.tile = next;
            self.next_tile = None;
        }
        self.is_moving = true;
    }

    pub(crate) fn change_move_target(&mut self, target: Location, effects: &mut Vec<Effect>) {
        self.pick_timer = 0;
        if self.activity == ActivityState::MakingSnowball {
            self.activity = ActivityState::Normal;
            self.activity_timer = 0;
            effects.push(Effect::SnowballWaitOver { human: self.id });
        }
        if self.can_move() {
            self.move_target = target;
        }
    }

    pub(crate) fn fall_down(&mut self, hit_from: Direction360, effects: &mut Vec<Effect>) {
        self.activity = ActivityState::Stunned;
        self.activity_timer = STUN_SUBTURNS;
        self.direction = hit_from.direction8().opposite();
        self.stop();
        effects.push(Effect::SnowballWaitOver { human: self.id });
    }

    pub(crate) fn stop(&mut self) {
        self.pick_timer = 0;
        self.tile = self.next_tile.take().unwrap_or(self.tile);
        self.location = self.tile.location();
        self.move_target = self.location;
        self.is_moving = false;
    }

    pub(crate) fn throw_at(&mut self, target: Location) {
        if self.snowballs >= 1 && !self.is_defeated_bot() {
            self.stop();
            self.direction = Direction360::from_components(target.x - self.location.x, target.y - self.location.y).direction8();
            self.snowballs -= 1;
        }
        self.pick_timer = 0;
        self.throw_timer = THROW_SUBTURNS;
    }

    pub(crate) fn start_making_snowball(&mut self) {
        if self.can_make_snowballs() {
            self.activity = ActivityState::MakingSnowball;
            self.activity_timer = SNOWBALL_CREATE_SUBTURNS;
            self.stop();
        }
    }

    pub(crate) fn start_bot_picking(&mut self) {
        let is_idle = self.can_move() && self.throw_timer == 0 && self.next_tile.is_none() && self.tile.contains(self.move_target);
        if self.is_bot() && !self.is_ghost && !self.is_defeated_bot() && is_idle {
            self.pick_timer = SNOWBALL_CREATE_SUBTURNS;
        }
    }

    pub(crate) fn variables(&self) -> [i64; 18] {
        let next = self.next_tile.unwrap_or(self.tile);
        [
            self.id.into(),
            self.location.x,
            self.location.y,
            self.tile.x.into(),
            self.tile.y.into(),
            self.direction.index().into(),
            self.hit_points.into(),
            self.snowballs.into(),
            self.bot.into(),
            self.activity_timer.into(),
            self.activity.to_wire().into(),
            next.x.into(),
            next.y.into(),
            self.move_target.x,
            self.move_target.y,
            self.score.into(),
            self.team.into(),
            self.user_id.into(),
        ]
    }
}

fn countdown(timer: i32) -> i32 {
    if timer > 0 { timer - 1 } else { timer }
}

fn stepped(from: i64, to: i64) -> i64 {
    from + (to - from).clamp(-MOVE_STEP, MOVE_STEP)
}
