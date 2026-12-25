use ahash::AHashMap;
use assets::gamedata::color_index;
use glam::DVec3;
use room::furni::{FurniState, FurniVisualization};
use room::wired_effect::{HighlightLook, HighlightType, Look};

use super::painter::UNDYED;
use crate::engine::pick::Target;
use crate::modules::game_avatar::Unit;
use crate::modules::game_avatar::carry::CarriedItem;
use crate::modules::game_avatar::unit_effect::UnitEffect;

const OUTLINE_STRENGTH: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Shown,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Touch {
    #[default]
    Usual,
    Through,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dress {
    pub visibility: Visibility,
    pub touch: Touch,
    pub opacity: f64,
    pub dye: u32,
    pub outline: Option<u32>,
    pub effect: Option<UnitEffect>,
    pub direction: Option<i32>,
    pub dance: Option<Option<u8>>,
    pub state: Option<i32>,
    pub carried: Option<Option<CarriedItem>>,
}

impl Default for Dress {
    fn default() -> Self {
        Self {
            visibility: Visibility::Shown,
            touch: Touch::Usual,
            opacity: 1.0,
            dye: UNDYED,
            outline: None,
            effect: None,
            direction: None,
            dance: None,
            state: None,
            carried: None,
        }
    }
}

impl Dress {
    pub fn over_look(&self, look: Look) -> Look {
        let highlight =
            self.outline.map_or(look.highlight, |color| HighlightLook { kind: HighlightType::Outline, strength: OUTLINE_STRENGTH, color });
        Look {
            alpha_multiplier: look.alpha_multiplier * self.opacity,
            click_through: match self.touch {
                Touch::Usual => look.click_through,
                Touch::Through => true,
                Touch::Solid => false,
            },
            highlight,
        }
    }

    pub fn exchange(&mut self, unit: &mut Unit) {
        if let Some(effect) = &mut self.effect {
            std::mem::swap(effect, &mut unit.effect);
        }
        if let Some(dance) = &mut self.dance {
            std::mem::swap(dance, &mut unit.dance);
        }
        if let Some(carried) = &mut self.carried {
            std::mem::swap(carried, &mut unit.carry);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub color: u32,
    pub brightness: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Floor(DVec3),
    Wall(DVec3),
}

pub struct Ghost {
    pub slot: usize,
    pub class: String,
    pub place: Place,
    pub visual: FurniVisualization,
    pub dye: u32,
    pub look: Look,
}

impl Ghost {
    pub fn new(class: String, place: Place, degrees: i32, state: i32, slot: usize) -> Self {
        let mut visual = FurniVisualization::new(FurniState::new(degrees, state, color_index(&class)), slot as u64);
        visual.receive(state, Default::default());
        visual.set_composed(true);
        Self { slot, class, place, visual, dye: UNDYED, look: Look::default() }
    }

    pub fn paint(&mut self, dress: &Dress) {
        self.dye = dress.dye;
        self.look = dress.over_look(Look { click_through: true, ..Look::default() });
        if dress.visibility == Visibility::Hidden {
            self.look.alpha_multiplier = 0.0;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintedTile {
    pub at: (i32, i32),
    pub color: u32,
    pub opacity: f32,
}

#[derive(Default)]
pub struct Dressing {
    pub units: AHashMap<i32, Dress>,
    pub floor: AHashMap<i32, Dress>,
    pub wall: AHashMap<i32, Dress>,
    pub light: Option<Light>,
    pub background: Option<u32>,
    pub walls: Visibility,
    pub ground: Visibility,
    pub ghosts: Vec<Ghost>,
    pub painted_floor: Vec<PaintedTile>,
    pub followed: Option<i32>,
}

impl Dressing {
    pub fn of(&self, target: Target) -> Option<&Dress> {
        let (dresses, id) = match target {
            Target::Unit(index) => (&self.units, index),
            Target::Furni(id) => (&self.floor, id),
            Target::WallItem(id) => (&self.wall, id),
        };
        if dresses.is_empty() { None } else { dresses.get(&id) }
    }

    pub fn hides(&self, target: Target) -> bool {
        (matches!(target, Target::WallItem(_)) && self.walls == Visibility::Hidden)
            || self.of(target).is_some_and(|dress| dress.visibility == Visibility::Hidden)
    }

    pub fn stops_clicks(&self, target: Target) -> bool {
        self.of(target).is_some_and(|dress| dress.touch == Touch::Solid)
    }

    pub fn look(&self, target: Target, look: Option<Look>) -> Look {
        let look = look.unwrap_or_default();
        self.of(target).map_or(look, |dress| dress.over_look(look))
    }

    pub fn dye(&self, target: Target) -> u32 {
        self.of(target).map_or(UNDYED, |dress| dress.dye)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dress_changes_only_what_it_is_for() {
        let mut dressing = Dressing::default();
        dressing.floor.insert(7, Dress { opacity: 0.5, dye: 0xFF0000, ..Dress::default() });
        dressing.units.insert(7, Dress { visibility: Visibility::Hidden, ..Dress::default() });
        assert_eq!(dressing.look(Target::Furni(7), None).alpha_multiplier, 0.5);
        assert_eq!(dressing.look(Target::WallItem(7), None), Look::default());
        assert_eq!((dressing.dye(Target::Furni(7)), dressing.dye(Target::Furni(8))), (0xFF0000, UNDYED));
        assert!(dressing.hides(Target::Unit(7)) && !dressing.hides(Target::Furni(7)));
    }

    #[test]
    fn clicks_stop_at_what_a_plugin_makes_solid() {
        let mut dressing = Dressing::default();
        for (index, touch) in [(1, Touch::Usual), (2, Touch::Through), (3, Touch::Solid)] {
            dressing.units.insert(index, Dress { touch, ..Dress::default() });
        }
        let through = Some(Look { click_through: true, ..Look::default() });
        let seen = [1, 2, 3].map(|index| (dressing.look(Target::Unit(index), None).click_through, dressing.look(Target::Unit(index), through).click_through));
        assert_eq!(seen, [(false, true), (true, true), (false, false)]);
        assert_eq!([1, 2, 3, 4].map(|index| dressing.stops_clicks(Target::Unit(index))), [false, false, true, false]);
    }

    #[test]
    fn hidden_walls_hide_what_hangs_on_them() {
        let dressing = Dressing { walls: Visibility::Hidden, ..Dressing::default() };
        assert!(dressing.hides(Target::WallItem(1)) && !dressing.hides(Target::Furni(1)));
    }

    #[test]
    fn an_outline_keeps_the_transparency_of_the_wired() {
        let dress = Dress { outline: Some(0x00FF00), touch: Touch::Through, ..Dress::default() };
        let look = dress.over_look(Look { alpha_multiplier: 0.3, ..Look::default() });
        assert_eq!((look.alpha_multiplier, look.click_through, look.highlight.color), (0.3, true, 0x00FF00));
    }
}
