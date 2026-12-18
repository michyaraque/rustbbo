mod behaviour;
mod branding;
mod logic;
pub mod pushable;
#[cfg(test)]
mod tests;
mod visualization;

use std::fmt::Write;

use assets::furni::Ink;
use assets::library::{AssetFrame, Library};
use proto::messages::StuffValues;

pub use visualization::FurniVisualization;

const LETTERS: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
const STILL_SEED: u64 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpriteTag {
    #[default]
    Plain,
    TurnOn,
    TurnOff,
}

impl SpriteTag {
    pub fn of(tag: &str) -> Self {
        match tag {
            "turn_on" => Self::TurnOn,
            "turn_off" => Self::TurnOff,
            _ => Self::Plain,
        }
    }

    pub fn is_switch(self) -> bool {
        self != Self::Plain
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
        out.clear();
        let size = library.furni.as_ref().and_then(|m| m.icon());
        let direction = size.map_or(0, |s| s.direction(0));
        let count = size.map_or(1, |s| s.layer_count().max(1));
        for index in 0..count {
            self.name.clear();
            let _ = write!(self.name, "{kind}_icon_{}", LETTERS.get(index).map_or('a', |&c| c as char));
            let Some(&frame) = library.asset(&self.name) else { continue };
            let data = size.and_then(|s| s.layer(direction, index));
            let (ax, ay) = frame.draw_offset();
            out.push(Layer {
                frame,
                x: ax,
                y: ay,
                relative_depth: index as f64,
                alpha: data.map_or(255, |d| d.alpha),
                color: size.map_or(0xFFFFFF, |s| s.color(color_id, index)),
                ink: data.map_or(Ink::Normal, |d| d.ink),
                ignore_mouse: true,
                external: false,
                shadow: false,
                tag: SpriteTag::Plain,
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
        self.still.reset(look.clone(), STILL_SEED);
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
