mod frames;
mod player;

pub use frames::{frame, frame_from_sequence, has_animation, is_immediate_change, size_data, size_value, start_frame, state_animation};
pub use player::{Change, Playback, advance_frames, change_animation, set_sub_animation, update_frames};

use assets::furni::{TRANSITION_FROM, TRANSITION_TO};

pub const FRAME_REPEAT_FOREVER: i32 = -1;
pub const SEQUENCE_NOT_DEFINED: i32 = -1;
pub const UPDATE_INTERVAL_MS: f64 = 41.0;

pub trait Dice {
    fn unit(&mut self) -> f64;
}

#[derive(Debug, Clone)]
pub struct XorShiftDice(u64);

impl XorShiftDice {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
}

impl Dice for XorShiftDice {
    fn unit(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub fn transition_to(id: i32) -> i32 {
    TRANSITION_TO as i32 + id
}

pub fn transition_from(id: i32) -> i32 {
    TRANSITION_FROM as i32 + id
}

pub fn is_transition_to(id: i32) -> bool {
    id >= TRANSITION_TO as i32 && id < TRANSITION_FROM as i32
}

pub fn is_transition_from(id: i32) -> bool {
    id >= TRANSITION_FROM as i32
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationFrame {
    id: i32,
    pub x: i32,
    pub y: i32,
    pub repeats: i32,
    frame_repeats: i32,
    remaining: i32,
    pub active_sequence: i32,
    pub active_sequence_offset: i32,
    pub last_frame: bool,
}

impl AnimationFrame {
    #[allow(clippy::too_many_arguments)]
    pub fn allocate(id: i32, x: i32, y: i32, repeats: i32, frame_repeats: i32, last: bool, sequence: i32, offset: i32) -> Self {
        let frame_repeats = if frame_repeats < 0 { FRAME_REPEAT_FOREVER } else { frame_repeats };
        Self {
            id,
            x,
            y,
            repeats: repeats.max(1),
            frame_repeats,
            remaining: frame_repeats,
            active_sequence: if sequence >= 0 { sequence } else { SEQUENCE_NOT_DEFINED },
            active_sequence_offset: if sequence >= 0 { offset } else { 0 },
            last_frame: last,
        }
    }

    pub fn id(&self, dice: &mut impl Dice) -> i32 {
        if self.id >= 0 { self.id } else { (-self.id as f64 * dice.unit()).floor() as i32 }
    }

    pub fn remaining(&self) -> i32 {
        if self.frame_repeats < 0 { FRAME_REPEAT_FOREVER } else { self.remaining }
    }

    pub fn set_remaining(&mut self, value: i32) {
        let mut v = value.max(0);
        if self.frame_repeats > 0 && v > self.frame_repeats {
            v = self.frame_repeats;
        }
        self.remaining = v;
    }
}

#[derive(Debug, Clone)]
pub struct AnimationState {
    animation_id: i32,
    pub after_transition: i32,
    pub over: bool,
    pub counter: i32,
    frames: Vec<Option<AnimationFrame>>,
    last_played: Vec<bool>,
    played: Vec<bool>,
    layer_count: usize,
}

impl Default for AnimationState {
    fn default() -> Self {
        Self {
            animation_id: -1,
            after_transition: 0,
            over: false,
            counter: 0,
            frames: Vec::new(),
            last_played: Vec::new(),
            played: Vec::new(),
            layer_count: 0,
        }
    }
}

impl AnimationState {
    pub fn clear(&mut self) {
        self.animation_id = -1;
        self.after_transition = 0;
        self.over = false;
        self.counter = 0;
        self.frames.clear();
        self.last_played.clear();
        self.played.clear();
        self.layer_count = 0;
    }

    pub fn animation_id(&self) -> i32 {
        self.animation_id
    }

    pub fn set_animation_id(&mut self, id: i32, dice: &mut impl Dice) {
        if id != self.animation_id {
            self.animation_id = id;
            self.reset(false, dice);
        }
    }

    pub fn set_layer_count(&mut self, count: usize, dice: &mut impl Dice) {
        self.layer_count = count;
        self.reset(true, dice);
    }

    fn reset(&mut self, full: bool, dice: &mut impl Dice) {
        if full {
            self.frames.clear();
        }
        self.over = false;
        self.counter = 0;
        let kept = self.frames.len();
        self.frames.resize(self.layer_count.max(kept), None);
        for f in self.frames.iter_mut().take(self.layer_count.min(kept)).flatten() {
            let id = f.id(dice);
            *f = AnimationFrame::allocate(id, f.x, f.y, f.repeats, 0, f.last_frame, SEQUENCE_NOT_DEFINED, 0);
        }
        self.last_played.clear();
        self.last_played.resize(self.layer_count, false);
        self.played.clear();
        self.played.resize(self.layer_count, false);
    }

    pub fn frame(&self, layer: usize) -> Option<&AnimationFrame> {
        if layer < self.layer_count { self.frames.get(layer).and_then(Option::as_ref) } else { None }
    }

    fn frame_mut(&mut self, layer: usize) -> Option<&mut AnimationFrame> {
        if layer < self.layer_count { self.frames.get_mut(layer).and_then(Option::as_mut) } else { None }
    }

    fn set_frame(&mut self, layer: usize, frame: Option<AnimationFrame>) {
        if layer < self.layer_count {
            self.frames[layer] = frame;
        }
    }

    fn played(&self, layer: usize) -> bool {
        if layer < self.layer_count { self.played[layer] } else { true }
    }

    pub fn last_played(&self, layer: usize) -> bool {
        if layer < self.layer_count { self.last_played[layer] } else { true }
    }

    fn set_played(&mut self, layer: usize, value: bool) {
        if layer < self.layer_count {
            self.played[layer] = value;
        }
    }

    fn set_last_played(&mut self, layer: usize, value: bool) {
        if layer < self.layer_count {
            self.last_played[layer] = value;
        }
    }
}

const INITIAL_UPDATE_TIME_MS: f64 = -1000.0;

#[derive(Debug, Clone, Copy)]
pub struct UpdateClock {
    last: f64,
}

impl Default for UpdateClock {
    fn default() -> Self {
        Self { last: INITIAL_UPDATE_TIME_MS }
    }
}

impl UpdateClock {
    pub fn due(&mut self, time_ms: f64) -> bool {
        if time_ms < self.last + UPDATE_INTERVAL_MS {
            return false;
        }
        self.last += UPDATE_INTERVAL_MS;
        if self.last + UPDATE_INTERVAL_MS < time_ms {
            self.last = time_ms - UPDATE_INTERVAL_MS;
        }
        true
    }
}
