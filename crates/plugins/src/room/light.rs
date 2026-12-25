use serde::{Deserialize, Serialize};

use crate::api::Scenery;
use crate::color::Color;
use crate::overlay::Anchor;

/// A light that only you see: `Light::on((4, 7)).color(Color::ORANGE).show()`. It lights the floor, the walls, the furni and the
/// users around it, and follows the user or the furni it is on.
///
/// It goes away when you leave the room or when the plugin stops.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Light {
    #[doc(hidden)]
    pub on: Anchor,
    #[doc(hidden)]
    pub color: Color,
    #[doc(hidden)]
    pub strength: u8,
    #[doc(hidden)]
    pub reach: f32,
    #[doc(hidden)]
    pub height: f32,
    #[doc(hidden)]
    pub flicker: u8,
}

impl Light {
    /// A white one on a tile, a user, a bot, a pet or a furni: `Light::on(&user)`. A corner has no light.
    pub fn on(place: impl Into<Anchor>) -> Self {
        Self { on: place.into(), color: Color::WHITE, strength: 100, reach: 4.0, height: 1.0, flicker: 0 }
    }

    /// Its colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// How strong it is: 100 is like a lamp, 0 is off and 200 is the most.
    pub fn strength(mut self, percent: u8) -> Self {
        self.strength = percent;
        self
    }

    /// How far it reaches, in tiles, up to 12.
    pub fn reach(mut self, tiles: f32) -> Self {
        self.reach = tiles;
        self
    }

    /// How high it is over what it is on, in tiles.
    pub fn height(mut self, tiles: f32) -> Self {
        self.height = tiles;
        self
    }

    /// How much it trembles, like a flame, from 0 to 100.
    pub fn flicker(mut self, percent: u8) -> Self {
        self.flicker = percent;
        self
    }

    /// Turns it on. What it gives back moves it, changes it or turns it off.
    pub fn show(&self) -> LightId {
        Scenery.place_light(self)
    }
}

/// A light that is in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LightId(#[doc(hidden)] pub u32);

impl LightId {
    /// Makes it like this other one, also in another place.
    pub fn change(self, light: &Light) {
        Scenery.change_light(self, light);
    }

    /// Turns it off.
    pub fn remove(self) {
        Scenery.remove_light(self);
    }
}

/// The air of the room, only for you: `Atmosphere::new().ambient(Color::BLUE, 90).contrast(110).show()`.
///
/// What is not said stays as the player has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Atmosphere {
    #[doc(hidden)]
    pub ambient: Option<(Color, u8)>,
    #[doc(hidden)]
    pub lamps: Option<u8>,
    #[doc(hidden)]
    pub halo: Option<u8>,
    #[doc(hidden)]
    pub brightness: Option<u8>,
    #[doc(hidden)]
    pub contrast: Option<u8>,
    #[doc(hidden)]
    pub saturation: Option<u8>,
    #[doc(hidden)]
    pub tint: Option<Color>,
    #[doc(hidden)]
    pub vignette: Option<u8>,
}

impl Atmosphere {
    /// The one the player has.
    pub const fn new() -> Self {
        Self { ambient: None, lamps: None, halo: None, brightness: None, contrast: None, saturation: None, tint: None, vignette: None }
    }

    /// The light where no lamp reaches: its colour, and from 0 (dark) to 255. The lamps shine over it.
    pub const fn ambient(mut self, color: Color, brightness: u8) -> Self {
        self.ambient = Some((color, brightness));
        self
    }

    /// How strong the lamps of the room are: 100 is as usual, 0 turns them off and 200 is the most.
    pub const fn lamps(mut self, percent: u8) -> Self {
        self.lamps = Some(percent);
        self
    }

    /// How much what shines glows around it, from 0 to 200.
    pub const fn halo(mut self, percent: u8) -> Self {
        self.halo = Some(percent);
        self
    }

    /// The brightness of the picture: 100 is as usual, up to 200.
    pub const fn brightness(mut self, percent: u8) -> Self {
        self.brightness = Some(percent);
        self
    }

    /// The contrast of the picture: 100 is as usual, up to 200.
    pub const fn contrast(mut self, percent: u8) -> Self {
        self.contrast = Some(percent);
        self
    }

    /// How vivid the colours are: 100 is as usual, 0 is black and white and 200 is the most.
    pub const fn saturation(mut self, percent: u8) -> Self {
        self.saturation = Some(percent);
        self
    }

    /// The picture seen as through a glass of this colour.
    pub const fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// How dark the edges of the screen are, from 0 to 100.
    pub const fn vignette(mut self, percent: u8) -> Self {
        self.vignette = Some(percent);
        self
    }

    /// This one with what another one says over it.
    pub fn over(self, last: Self) -> Self {
        Self {
            ambient: last.ambient.or(self.ambient),
            lamps: last.lamps.or(self.lamps),
            halo: last.halo.or(self.halo),
            brightness: last.brightness.or(self.brightness),
            contrast: last.contrast.or(self.contrast),
            saturation: last.saturation.or(self.saturation),
            tint: last.tint.or(self.tint),
            vignette: last.vignette.or(self.vignette),
        }
    }

    /// Gives this air to the room. `Scenery.usual_atmosphere()` goes back to the one of the player.
    pub fn show(&self) {
        Scenery.set_atmosphere(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_atmosphere_does_not_say_stays_as_it_was() {
        let night = Atmosphere::new().ambient(Color::BLUE, 60).contrast(110);
        let both = night.over(Atmosphere::new().contrast(90).vignette(30));
        assert_eq!(both, Atmosphere::new().ambient(Color::BLUE, 60).contrast(90).vignette(30));
    }

    #[test]
    fn a_light_is_on_a_tile_or_on_somebody() {
        let light = Light::on((3, 4)).color(Color::RED).strength(50).reach(2.0).height(0.5).flicker(30);
        assert_eq!(light.on, Anchor::Tile(crate::objects::Tile { x: 3, y: 4 }));
        assert_eq!((light.strength, light.reach, light.height, light.flicker), (50, 2.0, 0.5, 30));
    }
}
