mod badge;
mod beams;
mod behaviour;
pub mod bounce;
mod branding;
pub mod cuboid;
pub mod floating;
pub mod gift;
mod guild;
mod logic;
pub mod mannequin;
mod particles;
mod planets;
pub mod pushable;
mod shore;
pub mod sound_block;
#[cfg(test)]
mod tests;
mod visualization;

use std::fmt::Write;

use assets::furni::Ink;
use assets::library::{AssetFrame, Library};
use proto::messages::StuffValues;

pub use guild::GuildData;
pub use logic::{recolor_of, rental_state};
pub use particles::{Spark, SparkCanvas};
pub use shore::{Shore, Strip};
pub use visualization::{FurniVisualization, ThumbnailSlot, thumbnail_slot, view_direction};

const LETTERS: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
const STILL_SEED: u64 = 1;
const Z_MULTIPLIER: f64 = std::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpriteTag {
    #[default]
    Plain,
    TurnOn,
    TurnOff,
    Color1,
    Color2,
    Badge,
    StartStop,
    Reset,
    Increase,
    Decrease,
    Off,
    Activate,
    Deactivate,
}

impl SpriteTag {
    pub fn of(tag: &str) -> Self {
        match tag {
            "turn_on" => Self::TurnOn,
            "turn_off" => Self::TurnOff,
            "COLOR1" => Self::Color1,
            "COLOR2" => Self::Color2,
            "BADGE" => Self::Badge,
            "start_stop" => Self::StartStop,
            "reset" => Self::Reset,
            "inc" => Self::Increase,
            "dec" => Self::Decrease,
            "off" => Self::Off,
            "activate" => Self::Activate,
            "deactivate" => Self::Deactivate,
            _ => Self::Plain,
        }
    }

    pub fn is_switch(self) -> bool {
        matches!(self, Self::TurnOn | Self::TurnOff)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub frame: AssetFrame,
    pub x: i32,
    pub y: i32,
    pub relative_depth: f64,
    pub alpha: u8,
    pub color: u32,
    pub ink: Ink,
    pub ignore_mouse: bool,
    pub external: bool,
    pub shadow: bool,
    pub tag: SpriteTag,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FurniState {
    pub direction_degrees: i32,
    pub state: i32,
    pub color_id: u16,
    pub wrapping: Option<(i32, i32)>,
}

impl FurniState {
    pub fn new(direction_degrees: i32, state: i32, color_id: u16) -> Self {
        Self { direction_degrees, state, color_id, wrapping: None }
    }
}

pub fn footprint(xdim: u8, ydim: u8, direction_degrees: i32) -> (i32, i32) {
    let (w, l) = (xdim.max(1) as i32, ydim.max(1) as i32);
    if direction_degrees.rem_euclid(180) == 90 { (l, w) } else { (w, l) }
}

pub struct Visualizer {
    name: String,
    still: FurniVisualization,
}

impl Default for Visualizer {
    fn default() -> Self {
        Self { name: String::with_capacity(64), still: FurniVisualization::new(FurniState::default(), STILL_SEED) }
    }
}

impl Visualizer {
    pub fn icon_layers(&mut self, kind: &str, library: &Library, color_id: u16, out: &mut Vec<Layer>) {
        self.icon_layers_with(kind, library, color_id, None, out);
    }

    pub fn icon_layers_with(
        &mut self,
        kind: &str,
        library: &Library,
        color_id: u16,
        requested: Option<&GuildData>,
        out: &mut Vec<Layer>,
    ) {
        out.clear();
        let model = library.furni.as_ref();
        let size = model.and_then(|m| m.icon());
        let guild = model
            .filter(|m| visualization::wears_guild(m.visualization))
            .map(|_| requested.cloned().unwrap_or_default());
        let direction = size.map_or(0, |s| s.direction(0));
        let count = size.map_or(1, |s| s.layer_count().max(1));
        for index in 0..count {
            self.name.clear();
            let _ = write!(self.name, "{kind}_icon_{}", LETTERS.get(index).map_or('a', |&c| c as char));
            let data = size.and_then(|s| s.layer(direction, index));
            let tag = data.and_then(|d| d.tag.as_deref()).unwrap_or("");
            let badge = guild.is_some() && tag == "BADGE";
            let frame = if badge {
                AssetFrame { x: 0, y: 0, w: 0, h: 0, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false }
            } else {
                let Some(&frame) = library.asset(&self.name) else { continue };
                frame
            };
            let (ax, ay) = frame.draw_offset();
            let color = match (&guild, tag) {
                (Some(guild), "COLOR1") => guild.color1,
                (Some(guild), "COLOR2") => guild.color2,
                _ => size.map_or(0xFFFFFF, |s| s.color(color_id, index)),
            };
            out.push(Layer {
                frame,
                x: ax,
                y: ay,
                relative_depth: index as f64,
                alpha: data.map_or(255, |d| d.alpha),
                color,
                ink: data.map_or(Ink::Normal, |d| d.ink),
                ignore_mouse: true,
                external: badge,
                shadow: false,
                tag: SpriteTag::of(tag),
            });
        }
    }

    pub fn layers(&mut self, kind: &str, library: &Library, scale: u16, look: &FurniState, out: &mut Vec<Layer>) {
        self.layers_with(kind, library, scale, look, None, out);
    }

    pub fn layers_with(
        &mut self,
        kind: &str,
        library: &Library,
        scale: u16,
        look: &FurniState,
        values: Option<&StuffValues>,
        out: &mut Vec<Layer>,
    ) {
        self.layers_with_guild(kind, library, scale, look, values, None, out);
    }

    pub fn layers_with_guild(
        &mut self,
        kind: &str,
        library: &Library,
        scale: u16,
        look: &FurniState,
        values: Option<&StuffValues>,
        badge: Option<(u32, u32)>,
        out: &mut Vec<Layer>,
    ) {
        self.still.reset(look.clone(), STILL_SEED);
        self.still.set_guild_badge_image(badge);
        self.still.set_thumbnail(badge.map(|(w, h)| (w as u16, h as u16)));
        self.still.set_avatar_image(badge.map(|(w, h)| (w as u16, h as u16)));
        if let Some(values) = values {
            self.still.receive(look.state, values.clone());
        }
        self.still.update(kind, library, scale as i32, 0.0);
        out.extend_from_slice(self.still.layers());
    }
}

#[cfg(test)]
mod footprint_tests {
    use super::footprint;

    #[test]
    fn sideways_furni_swap_their_dimensions() {
        assert_eq!(footprint(2, 1, 0), (2, 1));
        assert_eq!(footprint(2, 1, 90), (1, 2));
        assert_eq!(footprint(2, 1, 270), (1, 2));
        assert_eq!(footprint(0, 0, 180), (1, 1));
    }
}
