use ahash::AHashMap;
use avatar::compose::{Composer, Placed, Pose, Posture, Scale};
use glam::DVec3;
use proto::messages::{RoomObjectCategory, RoomObjectRef, UnitKind};

use super::camera::Stage;
use super::darkness::Anchor;
use crate::engine::pick::Target;
use crate::host::{Boot, State};
use crate::imaging::portrait::StoreSource;
use crate::modules::game_avatar::render::pose;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Bounds {
    fn of(boxes: impl Iterator<Item = (i32, i32, i32, i32)>) -> Option<Self> {
        let joined = boxes.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
        let (left, top, right, bottom) = joined.filter(|b| b.0 < b.2 && b.1 < b.3)?;
        Some(Self { left: left.into(), top: top.into(), right: right.into(), bottom: bottom.into() })
    }

    fn middle(self) -> [f64; 2] {
        [(self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0]
    }
}

pub fn target(object: RoomObjectRef) -> Option<Target> {
    match object.category {
        RoomObjectCategory::Furniture => Some(Target::Furni(object.id)),
        RoomObjectCategory::WallItem => Some(Target::WallItem(object.id)),
        RoomObjectCategory::User => Some(Target::Unit(object.id)),
        RoomObjectCategory::Other(_) => None,
    }
}

pub fn exists(state: &State, object: RoomObjectRef) -> bool {
    target(object).is_some_and(|t| match t {
        Target::Furni(id) => state.furni.floor.contains_key(&id),
        Target::WallItem(id) => state.furni.wall.contains_key(&id),
        Target::Unit(index) => state.units.get(index).is_some(),
    })
}

pub fn location(state: &State, object: RoomObjectRef) -> Option<[f64; 2]> {
    let position = match target(object)? {
        Target::Furni(id) => state.furni.floor.get(&id)?.motion.position(),
        Target::Unit(index) => state.units.get(index)?.motion.position(),
        Target::WallItem(id) => {
            let anchor = state.furni.wall.get(&id)?.anchor?;
            return Some([anchor.x, anchor.y]);
        }
    };
    let (x, y, _) = state.room.as_ref()?.screen(position)?;
    Some([x, y])
}

pub fn bounds(state: &State, object: RoomObjectRef) -> Option<Bounds> {
    let single = |b: (i32, i32, i32, i32)| Bounds::of(std::iter::once(b));
    match target(object)? {
        Target::Furni(id) => {
            let layers = state.furni.floor.get(&id)?.visual.layers();
            Bounds::of(layers.iter().map(|l| (l.x, l.y, l.x + i32::from(l.frame.w), l.y + i32::from(l.frame.h))))
        }
        Target::WallItem(id) => {
            let anchor = state.furni.wall.get(&id)?.anchor?;
            single((anchor.left, anchor.top, anchor.right, anchor.bottom))
        }
        Target::Unit(index) => {
            let b = state.units.get(index)?.bounds?;
            single((b.left, b.top, b.right, b.bottom))
        }
    }
}

pub fn anchor(state: &State, object: RoomObjectRef) -> Option<Anchor> {
    Some(Anchor { location: location(state, object)?, middle: bounds(state, object).map(Bounds::middle) })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Look {
    posture: Posture,
    body: u8,
    head: u8,
    raised: bool,
}

struct Known {
    figure: String,
    look: Look,
    bounds: Bounds,
}

#[derive(Default)]
pub struct Figures {
    composer: Composer,
    parts: Vec<Placed>,
    known: AHashMap<i32, Known>,
}

impl Figures {
    pub fn body(&mut self, state: &mut State, boot: &Boot, object: RoomObjectRef) -> Option<Bounds> {
        let Some(Target::Unit(index)) = target(object) else { return bounds(state, object) };
        let unit = state.units.get(index)?;
        if matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) {
            return bounds(state, object);
        }
        let Pose { posture, body, head, .. } = pose(unit, 0.0);
        let head = if posture == Posture::Lay { body } else { head };
        let look = Look { posture, body, head, raised: unit.can_stand_up };
        if let Some(known) = self.known.get(&index).filter(|k| k.look == look && k.figure == unit.info.figure) {
            return Some(known.bounds);
        }
        let (avatar, gamedata) = (&boot.content.avatar, &boot.gamedata);
        let (inputs, pose) = (avatar.inputs(), Pose { posture, body, head, ..Pose::default() });
        let mut complete = true;
        let assets = &mut state.assets;
        self.composer.libraries(&inputs, &unit.figure, pose, |lib| {
            let (name, revision) = (avatar.map.name(lib), avatar.map.revision(lib));
            complete &= assets.library(name, || gamedata.figure_url(name, revision)).is_some();
        });
        self.composer.compose_scaled(&inputs, &StoreSource(&state.assets), &unit.figure, pose, Scale::Large, &mut self.parts);
        let (dx, dy) = if unit.can_stand_up { (0, 0) } else { self.composer.avatar_shift() };
        let boxes = self.parts.iter().map(|p| {
            let (x, y) = (p.x + dx, p.y + dy);
            (x, y, x + i32::from(p.frame.w), y + i32::from(p.frame.h))
        });
        let bounds = Bounds::of(boxes)?;
        if complete {
            self.known.insert(index, Known { figure: unit.info.figure.clone(), look, bounds });
        }
        Some(bounds)
    }

    pub fn face(&mut self, state: &mut State, boot: &Boot, object: RoomObjectRef) -> Option<Bounds> {
        let bounds = self.body(state, boot, object)?;
        let Some(Target::Unit(index)) = target(object) else { return Some(bounds) };
        let unit = state.units.get(index)?;
        if unit.effect.id == 0 || matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) {
            return Some(bounds);
        }
        let rise = self.composer.effect_rise(&boot.content.avatar.inputs(), pose(unit, 0.0));
        let shift = rise.head + if unit.can_stand_up { 0.0 } else { rise.figure };
        Some(Bounds { top: bounds.top + shift, bottom: bounds.bottom + shift, ..bounds })
    }

    pub fn retain(&mut self, state: &State) {
        self.known.retain(|&index, _| state.units.get(index).is_some());
    }
}

pub struct RoomStage<'a> {
    pub state: &'a mut State,
    pub boot: &'a Boot,
    pub figures: &'a mut Figures,
}

impl Stage for RoomStage<'_> {
    fn scale(&self) -> f64 {
        self.state.screen.room_scale.into()
    }

    fn set_scale(&mut self, scale: f64) {
        self.state.screen.scale_about_center(scale as f32);
    }

    fn focus(&self) -> [f64; 2] {
        let screen = &self.state.screen;
        screen.pan.map(|v| -f64::from(v) / f64::from(screen.room_factor()))
    }

    fn set_focus(&mut self, focus: [f64; 2]) {
        let screen = &mut self.state.screen;
        screen.pan = focus.map(|v| -(v as f32) * screen.room_factor());
    }

    fn point(&self, location: [f64; 3]) -> Option<[f64; 2]> {
        let (x, y, _) = self.state.room.as_ref()?.screen(DVec3::from_array(location))?;
        Some([x, y])
    }

    fn middle(&mut self, object: RoomObjectRef) -> Option<[f64; 2]> {
        bounds(self.state, object).map(Bounds::middle)
    }

    fn body(&mut self, object: RoomObjectRef) -> Option<[f64; 2]> {
        let [x, y] = location(self.state, object)?;
        let [dx, dy] = self.figures.body(self.state, self.boot, object).map(Bounds::middle).unwrap_or_default();
        Some([x + dx, y + dy])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_join_every_box_and_skip_empty_objects() {
        let joined = Bounds::of([(-10, -80, 20, 0), (0, -90, 30, -10)].into_iter()).unwrap();
        assert_eq!(joined, Bounds { left: -10.0, top: -90.0, right: 30.0, bottom: 0.0 });
        assert_eq!(joined.middle(), [10.0, -45.0]);
        assert_eq!(Bounds::of([(4, 4, 4, 4)].into_iter()), None);
        assert_eq!(Bounds::of(std::iter::empty()), None);
    }
}
