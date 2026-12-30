use ahash::AHashMap;
use assets::gamedata::color_index;
use glam::DVec3;
use proto::messages::FloorObject;
use room::furni::bounce::Bounce;
use room::furni::pushable::Rest;
use room::furni::{FurniState, FurniVisualization, gift};
use room::motion::MovingObject;
use room::planes::FloorHole;
use room::scene::WallLocation;

use super::carried::CarriedLike;
use super::furni_labels::LabelLogic;
use super::moving::{self, Reach};
use crate::scene::arrival::{Arrival, Arrivals, Present};

const HOLE_STATE: i32 = 0;

pub struct Furni {
    pub object: FloorObject,
    pub class: Box<str>,
    pub visual: FurniVisualization,
    pub ready: bool,
    pub motion: MovingObject,
    pub label_logic: LabelLogic,
    pub received_ms: f64,
    pub pushable: bool,
    pub rest: Rest,
    pub is_lamp: bool,
    pub is_window: bool,
    pub is_walked_on: bool,
    pub shone_ms: f64,
    pub high_score: bool,
    pub video: bool,
    pub hole_size: Option<(i32, i32)>,
    pub is_halved: bool,
    pub step_on: Option<(f64, f64)>,
    pub forum: bool,
    pub cuboid: Option<(f64, f64)>,
    pub bounce: Bounce,
    pub arrival: Arrival,
}

impl Furni {
    pub fn new(object: FloorObject, class: Box<str>, viewer: i32, received_ms: f64) -> Self {
        let look = FurniState::new(object.direction, 0, color_index(&class));
        let mut visual = FurniVisualization::new(look, object.id as u64);
        visual.set_wrapping(Some(gift::wrapping(object.extra)));
        visual.set_viewer(viewer);
        visual.receive(object.data.state_number(), object.data.values.clone());
        Self {
            motion: MovingObject::at(object_location(&object)),
            object,
            class,
            visual,
            ready: false,
            label_logic: LabelLogic::Other,
            received_ms,
            pushable: false,
            rest: Rest::default(),
            is_lamp: false,
            is_window: false,
            is_walked_on: false,
            shone_ms: f64::MIN,
            high_score: false,
            video: false,
            hole_size: None,
            is_halved: false,
            step_on: None,
            forum: false,
            cuboid: None,
            bounce: Bounce::default(),
            arrival: Arrival::default(),
        }
    }

    pub fn set_state(&mut self, state: i32) {
        self.object.data.state = state.to_string();
        self.visual.receive(state, self.object.data.values.clone());
    }
}

pub(super) fn floor_hole(id: i32, object: &FloorObject, size: Option<(i32, i32)>) -> Option<FloorHole> {
    let (width, height) = size.filter(|_| object.data.state_number() == HOLE_STATE)?;
    Some(FloorHole { id, x: object.x, y: object.y, width, height, invert: false })
}

pub(super) fn object_location(o: &FloorObject) -> DVec3 {
    DVec3::new(o.x as f64, o.y as f64, o.z)
}

pub struct WallFurni {
    pub ready: bool,
    pub class: Box<str>,
    pub type_id: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
    pub data: String,
    pub item_data: String,
    pub anchor: Option<WallAnchor>,
    pub front: Option<DVec3>,
    pub location: WallLocation,
    pub arrival: Arrival,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAnchor {
    pub x: f64,
    pub y: f64,
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConfirmedMove {
    pub id: i32,
    pub origin: DVec3,
    pub direction: i32,
}

#[derive(Default)]
pub struct FurniRegistry {
    pub floor: AHashMap<i32, Furni>,
    pub wall: AHashMap<i32, WallFurni>,
    pub invisible_hidden: bool,
    pub revision: u64,
    pub moving: Option<moving::FurniMove>,
    pub placing: Option<moving::FurniMove>,
    pub confirmed: Option<ConfirmedMove>,
    pub carried_at: Option<f64>,
    pub reach: Reach,
    pub carried_like: Option<CarriedLike>,
    pub photo_icon: Option<PhotoIcon>,
    floor_order: Arrivals,
    wall_order: Arrivals,
}

impl FurniRegistry {
    pub fn place(&mut self, id: i32, mut furni: Furni) {
        furni.arrival = match self.floor.get(&id) {
            Some(known) => known.arrival,
            None => self.floor_order.next(Present::when_empty(self.floor.is_empty())),
        };
        self.floor.insert(id, furni);
    }

    pub fn hang(&mut self, id: i32, mut furni: WallFurni) {
        furni.arrival = match self.wall.get(&id) {
            Some(known) => known.arrival,
            None => self.wall_order.next(Present::when_empty(self.wall.is_empty())),
        };
        self.wall.insert(id, furni);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhotoIcon {
    pub item: i32,
    pub tex: render::TexRect,
}
