use assets::furni::SizeData;

use super::{
    AnimationState, Dice, FRAME_REPEAT_FOREVER, SEQUENCE_NOT_DEFINED, frame, frame_from_sequence, has_animation, is_immediate_change,
    is_transition_from, is_transition_to, start_frame, transition_from, transition_to,
};

const FRAME_INCREASE: i32 = 1;

fn is_playing_transition(state: &AnimationState, id: i32) -> bool {
    let current = state.animation_id();
    (is_transition_from(current) || is_transition_to(current)) && id == state.after_transition && !state.over
}

fn current_state(state: &AnimationState) -> i32 {
    let id = state.animation_id();
    if is_transition_from(id) || is_transition_to(id) { state.after_transition } else { id }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub transitions: bool,
    pub resetting: bool,
}

impl Default for Change {
    fn default() -> Self {
        Self { transitions: true, resetting: false }
    }
}

pub fn set_sub_animation(state: &mut AnimationState, id: i32, size: Option<&SizeData>, dice: &mut impl Dice) -> bool {
    change_animation(state, id, size, Change::default(), dice)
}

fn route(state: &mut AnimationState, id: &mut i32, size: Option<&SizeData>, current: i32) {
    let from = transition_from(current);
    if has_animation(size, from) {
        state.after_transition = *id;
        *id = from;
    } else {
        let to = transition_to(*id);
        if has_animation(size, to) {
            state.after_transition = *id;
            *id = to;
        }
    }
}

pub fn change_animation(state: &mut AnimationState, mut id: i32, size: Option<&SizeData>, change: Change, dice: &mut impl Dice) -> bool {
    let before = state.animation_id();
    if change.transitions {
        if is_playing_transition(state, id) {
            return false;
        }
        let current = current_state(state);
        if id != current {
            if !is_immediate_change(size, id, current) {
                route(state, &mut id, size, current);
            }
        } else if is_transition_from(before) {
            let to = transition_to(id);
            if has_animation(size, to) {
                state.after_transition = id;
                id = to;
            }
        } else if !is_transition_to(before) && change.resetting {
            route(state, &mut id, size, current);
        }
    }
    if before != id {
        state.set_animation_id(id, dice);
        true
    } else {
        false
    }
}

pub fn update_frames(
    state: &mut AnimationState,
    size: Option<&SizeData>,
    direction: i32,
    layer_count: usize,
    reset: bool,
    dice: &mut impl Dice,
) -> u64 {
    let id = state.animation_id();
    advance_frames(state, Playback { id, direction, layer_count, reset, increase: FRAME_INCREASE }, size, dice)
}

#[derive(Debug, Clone, Copy)]
pub struct Playback {
    pub id: i32,
    pub direction: i32,
    pub layer_count: usize,
    pub reset: bool,
    pub increase: i32,
}

pub fn advance_frames(state: &mut AnimationState, playback: Playback, size: Option<&SizeData>, dice: &mut impl Dice) -> u64 {
    let Playback { id, direction, layer_count, reset, increase } = playback;
    if state.over && !reset {
        return 0;
    }
    let mut counter = state.counter;
    if counter == 0 {
        counter = start_frame(size, id, dice);
    }
    counter += increase;
    state.counter = counter;
    let mut changed = 0u64;
    state.over = true;
    for layer in (0..layer_count).rev() {
        let mut played = state.played(layer);
        if !played || reset {
            let mut last_played = state.last_played(layer);
            if let Some(f) = state.frame(layer)
                && f.last_frame
                && f.remaining() <= increase
            {
                last_played = true;
            }
            let mut advance = reset || state.frame(layer).is_none();
            if !advance
                && let Some(f) = state.frame_mut(layer)
                && f.remaining() >= 0
            {
                f.set_remaining(f.remaining() - increase);
                advance = f.remaining() <= 0;
            }
            if advance {
                let previous = state.frame(layer).copied();
                let sequence = previous.map_or(SEQUENCE_NOT_DEFINED, |f| f.active_sequence);
                let next = if sequence == SEQUENCE_NOT_DEFINED {
                    frame(size, id, direction, layer, counter, dice)
                } else {
                    let offset = previous.map_or(0, |f| f.active_sequence_offset + f.repeats);
                    frame_from_sequence(size, id, direction, layer, sequence, offset, counter, dice)
                };
                state.set_frame(layer, next);
                if layer < 64 {
                    changed |= 1 << layer;
                }
            }
            match state.frame(layer) {
                Some(f) if f.remaining() != FRAME_REPEAT_FOREVER => state.over = false,
                _ => {
                    last_played = true;
                    played = true;
                }
            }
            state.set_last_played(layer, last_played);
            state.set_played(layer, played);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use assets::furni::FurniModel;

    use super::*;
    use crate::animation::{XorShiftDice, size_data};

    fn model() -> FurniModel {
        let json = r#"{"visualizationType":"furniture_animated","visualizations":[{"size":64,"layerCount":1,"angle":45,
            "animations":{"0":{"layers":{"0":{"frameRepeat":2,"loopCount":0,"frameSequences":{"0":{"frames":{"0":{"id":0},"1":{"id":1},"2":{"id":1},"3":{"id":2,"offsets":{"0":{"direction":2,"x":5}}}}}}}}},
                          "1":{"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":9}}}}}}},
                          "5":{"transitionFrom":0,"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":7}}}}}}}}}]}"#;
        FurniModel::from_json(serde_json::from_str(json).unwrap()).unwrap()
    }

    fn ids(state: &mut AnimationState, size: Option<&SizeData>, steps: usize, dice: &mut XorShiftDice) -> Vec<(i32, i32)> {
        (0..steps)
            .map(|_| {
                update_frames(state, size, 2, 1, false, dice);
                state.frame(0).map_or((-1, 0), |f| (f.id(dice), f.x))
            })
            .collect()
    }

    #[test]
    fn frames_hold_for_their_repeats_and_use_directional_offsets() {
        let m = model();
        let size = size_data(&m, 64);
        let mut dice = XorShiftDice::new(7);
        let mut state = AnimationState::default();
        state.set_layer_count(1, &mut dice);
        assert!(set_sub_animation(&mut state, 0, size, &mut dice));
        let seen = ids(&mut state, size, 10, &mut dice);
        assert_eq!(seen, vec![(0, 0), (0, 0), (1, 0), (1, 0), (1, 0), (1, 0), (2, 5), (2, 5), (0, 0), (0, 0)]);
    }

    #[test]
    fn leaving_an_animation_plays_its_transition_first() {
        let m = model();
        let size = size_data(&m, 64);
        let mut dice = XorShiftDice::new(3);
        let mut state = AnimationState::default();
        state.set_layer_count(1, &mut dice);
        set_sub_animation(&mut state, 0, size, &mut dice);
        assert!(set_sub_animation(&mut state, 1, size, &mut dice));
        assert_eq!((state.animation_id(), state.after_transition), (transition_from(0), 1));
        assert!(!set_sub_animation(&mut state, 1, size, &mut dice), "the running transition already leads there");
        update_frames(&mut state, size, 2, 1, false, &mut dice);
        assert_eq!(state.frame(0).unwrap().id(&mut dice), 7);
        assert!(state.over);
    }
}
