use ahash::AHashMap;
use avatar::figure::{FigureEntry, parse_figure};
use glam::DVec3;
use proto::messages::{RoomUnit, UnitKind};
use room::motion::MovingObject;

use super::pet::PetUnit;
use super::render::SpriteBounds;
use super::unit_effect::UnitEffect;
use super::{actions, additions, carry, game, habbicon, look, moving};
use crate::host::State;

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

pub fn own_unit(state: &State) -> Option<i32> {
    let me = state.me.as_ref()?.id;
    state.units.map.iter().find(|(_, u)| u.info.web_id == me && u.info.kind == UnitKind::User).map(|(&i, _)| i)
}

pub(super) fn tile_of(unit: &Unit) -> (i32, i32) {
    let p = unit.motion.position();
    (p.x.round() as i32, p.y.round() as i32)
}
