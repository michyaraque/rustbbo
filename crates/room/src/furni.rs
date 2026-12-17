use std::fmt::Write;

use assets::furni::{FurniModel, Ink, SizeData, TRANSITION_TO};
use assets::library::{AssetFrame, Library};

pub const UPDATE_MS: f64 = 41.0;
const SQRT_HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;
const LETTERS: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";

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
}

#[derive(Debug, Clone, Default)]
pub struct FurniState {
    pub direction_degrees: i32,
    pub state: i32,
    pub color_id: u16,
    pub wrapping: Option<(i32, i32)>,
    animation: Option<u32>,
    pending: Option<u32>,
    counter: u32,
    elapsed: f64,
}

impl FurniState {
    pub fn new(direction_degrees: i32, state: i32, color_id: u16) -> Self {
        Self { direction_degrees, state, color_id, ..Default::default() }
    }

    pub fn set_state(&mut self, model: &FurniModel, state: i32) {
        if state == self.state && self.animation.is_some() {
            return;
        }
        self.state = state;
        let size = model.sizes.last();
        let transition = size.and_then(|s| s.animation(TRANSITION_TO + state as u32)).map(|a| a.id);
        match transition {
            Some(t) => {
                self.animation = Some(t);
                self.pending = Some(state as u32);
            }
            None => {
                self.animation = Some(state as u32);
                self.pending = None;
            }
        }
        self.counter = 0;
    }

    pub fn advance(&mut self, model: &FurniModel, dt_ms: f64) -> bool {
        self.elapsed += dt_ms;
        let mut changed = false;
        while self.elapsed >= UPDATE_MS {
            self.elapsed -= UPDATE_MS;
            self.counter = self.counter.wrapping_add(1);
            changed = true;
        }
        if self.elapsed > UPDATE_MS * 4.0 {
            self.elapsed = 0.0;
        }
        if let (Some(next), Some(size)) = (self.pending, model.sizes.last()) {
            let done = self
                .animation
                .and_then(|a| size.animation(a))
                .is_none_or(|a| a.layers.iter().all(|l| l.frame(self.counter).is_none_or(|(_, finished)| finished)));
            if done {
                self.animation = Some(next);
                self.pending = None;
                self.counter = 0;
            }
        }
        changed && model.sizes.iter().any(|s| !s.animations.is_empty())
    }

    fn animation_id(&self) -> u32 {
        self.animation.unwrap_or(self.state.max(0) as u32)
    }
}

pub fn footprint(xdim: u8, ydim: u8, direction_degrees: i32) -> (i32, i32) {
    let (w, l) = (xdim.max(1) as i32, ydim.max(1) as i32);
    if direction_degrees.rem_euclid(180) == 90 { (l, w) } else { (w, l) }
}

pub struct Visualizer {
    name: String,
}

impl Default for Visualizer {
    fn default() -> Self {
        Self { name: String::with_capacity(64) }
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
            });
        }
    }

    pub fn layers(&mut self, kind: &str, library: &Library, scale: u16, state: &FurniState, out: &mut Vec<Layer>) {
        let Some(model) = library.furni.as_ref() else {
            return;
        };
        let Some(size) = model.size(scale) else {
            return;
        };
        let direction = size.direction(state.direction_degrees);
        let animation = size.animation(state.animation_id());
        for index in 0..size.layer_count() {
            let Some(data) = size.layer(direction, index) else {
                continue;
            };
            let mut frame_id = 0;
            let (mut ox, mut oy) = (0, 0);
            if let Some((f, _)) =
                animation.and_then(|a| a.layers.iter().find(|l| l.layer as usize == index)).and_then(|l| l.frame(state.counter))
            {
                frame_id = f.id.max(0);
                ox = f.x as i32;
                oy = f.y as i32;
            }
            if let Some((packet, ribbon)) = state.wrapping {
                frame_id = if index <= 1 { packet } else { ribbon };
            }
            let Some(frame) = self.lookup(library, kind, size, Letter::Index(index), direction, frame_id) else {
                continue;
            };
            let (ax, ay) = frame.draw_offset();
            out.push(Layer {
                frame,
                x: ax + data.x as i32 + ox,
                y: ay + data.y as i32 + oy,
                relative_depth: (data.depth as f64 - index as f64 * 0.001) * SQRT_HALF,
                alpha: data.alpha,
                color: size.color(state.color_id, index),
                ink: data.ink,
                ignore_mouse: data.ignore_mouse,
            });
        }
        let shadow_frame = state.wrapping.map_or(0, |(_, ribbon)| ribbon);
        if let Some(frame) = self.lookup(library, kind, size, Letter::Shadow, direction, shadow_frame) {
            let (ax, ay) = frame.draw_offset();
            out.push(Layer {
                frame,
                x: ax,
                y: ay,
                relative_depth: SQRT_HALF,
                alpha: 48,
                color: 0xFFFFFF,
                ink: Ink::Normal,
                ignore_mouse: true,
            });
        }
    }

    fn lookup(&mut self, library: &Library, kind: &str, size: &SizeData, letter: Letter, direction: u16, frame: i32) -> Option<AssetFrame> {
        self.name.clear();
        let _ = match letter {
            Letter::Index(i) => {
                write!(self.name, "{kind}_{}_{}_{direction}_{frame}", size.size, LETTERS.get(i).map_or('a', |&c| c as char))
            }
            Letter::Shadow => write!(self.name, "{kind}_{}_sd_{direction}_{frame}", size.size),
        };
        library.asset(&self.name).copied()
    }
}

enum Letter {
    Index(usize),
    Shadow,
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
