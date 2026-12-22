use assets::furni::{FurniModel, SizeData};

use super::{DEFAULT_ANIMATION, FurniVisualization};
use crate::animation::{
    Change, Playback, advance_frames, change_animation, has_animation, is_transition_from, is_transition_to, size_data,
};
use crate::furni::behaviour::{Behaviour, Request};
use crate::furni::gift;

const FRAME_INCREASE: i32 = 1;
const FIREWORKS_RIBBON_LAYER: usize = 2;

impl FurniVisualization {
    pub(super) fn set_animation(&mut self, model: &FurniModel, id: i32) {
        let Some(behaviour) = self.behaviour.as_mut() else { return };
        if !behaviour.is_animated() {
            return;
        }
        if let Request::Play(id) = behaviour.request(id, self.direction) {
            self.play(model, id);
        }
    }

    fn play(&mut self, model: &FurniModel, id: i32) {
        let resetting = self.behaviour.is_some_and(|b| b.resetting());
        let change = Change { transitions: self.state >= 0, resetting };
        change_animation(&mut self.animation, id, size_data(model, self.animation_scale), change, &mut self.dice);
    }

    pub(super) fn update_animation(&mut self, model: &FurniModel, scale: i32) -> u64 {
        let animation = &self.animation;
        if let Some(next) = self.behaviour.as_mut().and_then(|b| b.next_queued(|layer| animation.last_played(layer))) {
            self.play(model, next);
        }
        if scale != self.animation_scale {
            self.animation_scale = scale;
            self.animated_layer_count = size_data(model, scale).map_or(0, SizeData::layer_count);
            self.animation.set_layer_count(self.animated_layer_count, &mut self.dice);
        }
        let increase = self.behaviour.as_mut().map_or(FRAME_INCREASE, |b| b.frame_increase(&self.data));
        let mut changed = 0;
        if !self.animation.over || self.reset_animation {
            let size = size_data(model, scale);
            let playback = Playback {
                id: self.frames_animation(size),
                direction: self.direction,
                layer_count: self.animated_layer_count,
                reset: self.reset_animation,
                increase,
            };
            changed = advance_frames(&mut self.animation, playback, size, &mut self.dice);
            let id = self.animation.animation_id();
            if self.animation.over && (is_transition_from(id) || is_transition_to(id)) {
                let after = self.animation.after_transition;
                self.set_animation(model, after);
                self.animation.over = false;
            }
        }
        self.reset_animation = false;
        changed
    }

    fn frames_animation(&self, size: Option<&SizeData>) -> i32 {
        if self.behaviour.is_some_and(|b| b.fixed_animation()) {
            return DEFAULT_ANIMATION;
        }
        let id = self.animation.animation_id();
        if id != DEFAULT_ANIMATION && has_animation(size, id) { id } else { DEFAULT_ANIMATION }
    }

    pub(super) fn frame_number(&mut self, behaviour: Behaviour, tag: &str, layer: usize) -> i32 {
        match behaviour {
            Behaviour::GiftWrapped => {
                let (packet, ribbon) = self.look.wrapping.unwrap_or((0, 0));
                return if layer <= 1 { packet } else { ribbon };
            }
            Behaviour::GiftWrappedFireworks if self.look.state <= DEFAULT_ANIMATION && layer <= FIREWORKS_RIBBON_LAYER => {
                let (packet, ribbon) = gift::fireworks_wrapping(self.look.wrapping.unwrap_or_default());
                return if layer < FIREWORKS_RIBBON_LAYER { packet } else { ribbon };
            }
            Behaviour::Static => return 0,
            _ => {}
        }
        if let Some(digit) = behaviour.digit(tag, self.animation.animation_id(), &self.data) {
            return digit;
        }
        match self.animation.frame(layer) {
            Some(f) => f.id(&mut self.dice),
            None => 0,
        }
    }
}
