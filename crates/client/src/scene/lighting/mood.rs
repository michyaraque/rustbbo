use render::Grade;

use super::Air;
use super::glowing::eased;
use crate::engine::options::{FULL_LIGHT, RoomLighting};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mood {
    pub ambient: [f32; 3],
    pub outside: [f32; 3],
    pub strength: f32,
    pub halo: f32,
    pub contact: f32,
    pub daylight: [f32; 3],
    pub grade: Option<Grade>,
}

const CHANGE_SECONDS: f32 = 0.28;
const SUN: [f32; 3] = [0.98, 0.88, 0.64];
const MOON: [f32; 3] = [0.5, 0.68, 0.98];
const INDOORS: f32 = 0.8;
const DUSK: f32 = 2.1;
const SOFT: Mood =
    Mood { ambient: [0.84, 0.83, 0.88], outside: [1.0; 3], strength: 0.75, halo: 0.35, contact: 0.8, daylight: SUN, grade: None };
const NIGHT: Mood = Mood {
    ambient: [0.23, 0.27, 0.46],
    outside: [1.0; 3],
    strength: 1.25,
    halo: 0.85,
    contact: 1.0,
    daylight: MOON,
    grade: Some(Grade { brightness: 1.0, contrast: 1.06, saturation: 1.08, tint: [1.0; 3], vignette: 0.28 }),
};

impl Mood {
    pub const PLAIN: Self =
        Self { ambient: [1.0; 3], outside: [1.0; 3], strength: 0.0, halo: 0.0, contact: 0.0, daylight: [0.0; 3], grade: None };

    pub fn toward(&self, goal: &Self, dt: f32) -> Self {
        let ease = |from: f32, to: f32| eased(from, to, CHANGE_SECONDS, dt);
        let color = |from: [f32; 3], to: [f32; 3]| std::array::from_fn(|channel| ease(from[channel], to[channel]));
        let (own, wanted) = (self.grade.unwrap_or_default(), goal.grade.unwrap_or_default());
        let grade = Grade {
            brightness: ease(own.brightness, wanted.brightness),
            contrast: ease(own.contrast, wanted.contrast),
            saturation: ease(own.saturation, wanted.saturation),
            tint: color(own.tint, wanted.tint),
            vignette: ease(own.vignette, wanted.vignette),
        };
        Self {
            ambient: color(self.ambient, goal.ambient),
            outside: color(self.outside, goal.outside),
            strength: goal.strength,
            halo: ease(self.halo, goal.halo),
            contact: ease(self.contact, goal.contact),
            daylight: color(self.daylight, goal.daylight),
            grade: Some(grade).filter(|&grade| grade != Grade::default()),
        }
    }

    fn of(lighting: RoomLighting, strength: u8) -> Option<Self> {
        let mood = match lighting {
            RoomLighting::Off => return None,
            RoomLighting::Soft => SOFT,
            RoomLighting::Night => NIGHT,
        };
        Some(Self { strength: mood.strength * f32::from(strength) / f32::from(FULL_LIGHT), ..mood })
    }

    pub fn with_windows(self) -> Self {
        if self.daylight == [0.0; 3] {
            return self;
        }
        Self { ambient: self.ambient.map(|channel| channel * INDOORS), ..self }
    }

    pub fn dimmed(self, color: u32) -> Self {
        let channel = |shift: u32| ((color >> shift) & 0xFF) as f32 / 255.0;
        let color = [channel(16), channel(8), channel(0)];
        let is_dark = color[0] + color[1] + color[2] < DUSK;
        Self { ambient: color, outside: color, daylight: if is_dark { MOON } else { self.daylight }, ..self }
    }

    fn with(self, air: &Air) -> Self {
        let own = self.grade.unwrap_or_default();
        let grade = Grade {
            brightness: own.brightness * air.brightness.unwrap_or(1.0),
            contrast: air.contrast.unwrap_or(own.contrast),
            saturation: air.saturation.unwrap_or(own.saturation),
            tint: air.tint.unwrap_or(own.tint),
            vignette: air.vignette.unwrap_or(own.vignette),
        };
        Self {
            ambient: air.ambient.unwrap_or(self.ambient),
            outside: self.outside,
            strength: self.strength * air.lamps.unwrap_or(1.0),
            halo: air.halo.unwrap_or(self.halo),
            contact: self.contact,
            daylight: self.daylight.map(|channel| channel * air.lamps.unwrap_or(1.0)),
            grade: Some(grade).filter(|&grade| grade != Grade::default()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wishes<'a> {
    pub lighting: RoomLighting,
    pub strength: u8,
    pub air: &'a Air,
    pub has_own_lamps: bool,
    pub is_slow: bool,
}

impl Wishes<'_> {
    pub fn mood(&self) -> Option<Mood> {
        let asked = !self.is_slow && (self.has_own_lamps || *self.air != Air::default());
        Mood::of(self.lighting, self.strength).or(asked.then_some(Mood { halo: SOFT.halo, ..Mood::PLAIN })).map(|mood| mood.with(self.air))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Air =
        Air { ambient: None, lamps: None, halo: None, brightness: None, contrast: None, saturation: None, tint: None, vignette: None };

    fn wishes(lighting: RoomLighting, air: &Air) -> Wishes<'_> {
        Wishes { lighting, strength: FULL_LIGHT, air, has_own_lamps: false, is_slow: false }
    }

    #[test]
    fn lights_that_are_off_only_wake_up_for_a_plugin() {
        let off = wishes(RoomLighting::Off, &NOTHING);
        assert_eq!(off.mood(), None);
        assert_eq!(Wishes { has_own_lamps: true, ..off }.mood(), Some(Mood { halo: SOFT.halo, ..Mood::PLAIN }));
        assert_eq!(Wishes { has_own_lamps: true, is_slow: true, ..off }.mood(), None);
    }

    #[test]
    fn the_strength_of_the_player_and_the_one_of_a_plugin_are_multiplied() {
        let air = Air { lamps: Some(0.5), contrast: Some(1.2), ..NOTHING };
        let mood = Wishes { strength: 150, ..wishes(RoomLighting::Night, &air) }.mood().expect("they are on");
        assert!((mood.strength - NIGHT.strength * 0.75).abs() < 0.001);
        assert_eq!(mood.grade.map(|grade| (grade.contrast, grade.saturation)), Some((1.2, 1.08)));
    }

    #[test]
    fn the_dimmer_of_the_room_is_its_ambient_light() {
        let dimmed = NIGHT.dimmed(0x8000FF);
        assert_eq!((dimmed.ambient, dimmed.outside), ([128.0 / 255.0, 0.0, 1.0], dimmed.ambient));
    }
}
