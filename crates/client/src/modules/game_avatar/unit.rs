use std::cell::Cell;

use ahash::AHashMap;
use avatar::figure::{FigureEntry, parse_figure};
use glam::DVec3;
use proto::messages::{RoomUnit, UnitKind};
use room::motion::MovingObject;

use super::ahead::{Ahead, Trust};
use super::cadence::Cadence;
use super::pet::PetUnit;
use super::render::SpriteBounds;
use super::unit_effect::UnitEffect;
use super::{actions, additions, carry, game, habbicon, look, moving};
use crate::host::State;
use crate::scene::arrival::{Arrival, Arrivals, Present};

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
    pub(super) concealed: Option<Box<RoomUnit>>,
    pub game: Option<game::GameLook>,
    pub arrival: Arrival,
    pub(super) ahead: Option<Ahead>,
    pub(super) trust: Trust,
    pub(super) cadence: Cadence,
}

impl Unit {
    pub fn user_id(&self) -> Option<i32> {
        (self.info.kind == UnitKind::User).then_some(self.info.web_id)
    }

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
            arrival: Arrival::default(),
            ahead: None,
            trust: Trust::Full,
            cadence: Cadence::default(),
            info,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sought {
    user_id: i32,
    arrivals: u64,
    index: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WayAhead {
    pub index: i32,
    pub tiles: Vec<(i32, i32)>,
}

#[derive(Default)]
pub struct Units {
    pub map: AHashMap<i32, Unit>,
    pub moving: Option<moving::UnitMove>,
    pub ways_ahead: Vec<WayAhead>,
    arrivals: u64,
    order: Arrivals,
    sought: Cell<Option<Sought>>,
}

fn is_user(unit: &Unit, user_id: i32) -> bool {
    unit.info.web_id == user_id && unit.info.kind == UnitKind::User
}

impl Units {
    pub fn arrivals(&self) -> u64 {
        self.arrivals
    }

    pub fn insert(&mut self, index: i32, mut unit: Unit) {
        self.arrivals += 1;
        unit.arrival = match self.map.get(&index) {
            Some(known) => known.arrival,
            None => self.order.next(Present::when_empty(self.map.is_empty())),
        };
        self.map.insert(index, unit);
    }

    pub fn index_of_user(&self, user_id: i32) -> Option<i32> {
        let holds = |index: i32| self.get(index).is_some_and(|unit| is_user(unit, user_id));
        if let Some(sought) = self.sought.get()
            && (sought.user_id, sought.arrivals) == (user_id, self.arrivals)
            && sought.index.is_none_or(holds)
        {
            return sought.index;
        }
        let index = self.map.iter().find(|(_, unit)| is_user(unit, user_id)).map(|(&index, _)| index);
        self.sought.set(Some(Sought { user_id, arrivals: self.arrivals, index }));
        index
    }

    pub fn get(&self, index: i32) -> Option<&Unit> {
        self.map.get(&index)
    }
}

pub fn own_unit(state: &State) -> Option<i32> {
    state.units.index_of_user(state.me.as_ref()?.id)
}

pub(super) fn tile_of(unit: &Unit) -> (i32, i32) {
    let p = unit.motion.position();
    (p.x.round() as i32, p.y.round() as i32)
}
