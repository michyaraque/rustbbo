use room::furni::SpriteTag;

use crate::engine::pick::Target;
use crate::host::{Ctx, State};

const DICE_LOGIC: &str = "furniture_dice";
const WELCOME_GIFT_LOGIC: &str = "furniture_welcome_gift";
const COUNTER_CLOCK_LOGIC: &str = "furniture_counter_clock";
const FIREWORKS_LOGIC: &str = "furniture_fireworks";
const HOCKEY_SCORE_LOGIC: &str = "furniture_hockey_score";
const DICE_CLOSED: i32 = 0;
const DICE_WAITING: i32 = 100;
const START_STOP: i32 = 1;
const RESET: i32 = 2;
const DECREASE: i32 = 1;
const INCREASE: i32 = 2;
const SWITCH_OFF: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    State(i32),
    StateTwice(i32),
    ThrowDice,
    CloseDice,
    Nothing,
}

pub fn double_clicked(logic: &str, tag: SpriteTag, state: i32) -> Option<Use> {
    Some(match (logic, tag) {
        (COUNTER_CLOCK_LOGIC | FIREWORKS_LOGIC, SpriteTag::StartStop) => Use::State(START_STOP),
        (COUNTER_CLOCK_LOGIC | FIREWORKS_LOGIC, SpriteTag::Reset) => Use::State(RESET),
        (COUNTER_CLOCK_LOGIC, _) => Use::State(START_STOP),
        (HOCKEY_SCORE_LOGIC, _) => Use::State(SWITCH_OFF),
        (DICE_LOGIC, _) if tag == SpriteTag::Activate || matches!(state, DICE_CLOSED | DICE_WAITING) => Use::ThrowDice,
        (DICE_LOGIC, SpriteTag::Deactivate) => Use::CloseDice,
        (DICE_LOGIC, _) => Use::Nothing,
        (WELCOME_GIFT_LOGIC, _) => Use::StateTwice(0),
        _ => return None,
    })
}

pub fn state_when_used(logic: &str) -> Option<i32> {
    match logic {
        COUNTER_CLOCK_LOGIC => Some(START_STOP),
        HOCKEY_SCORE_LOGIC => Some(SWITCH_OFF),
        _ => None,
    }
}

pub fn clicked(logic: &str, tag: SpriteTag) -> Option<i32> {
    match (logic, tag) {
        (HOCKEY_SCORE_LOGIC, SpriteTag::Increase) => Some(INCREASE),
        (HOCKEY_SCORE_LOGIC, SpriteTag::Decrease) => Some(DECREASE),
        _ => None,
    }
}

fn change_state(ctx: &mut Ctx, id: i32, state: i32) {
    if ctx.state.may_change_state(Target::Furni(id)) {
        ctx.send("UseFurniture", |w| {
            w.int(id).int(state);
        });
    }
}

pub fn apply(ctx: &mut Ctx, id: i32, used: Use) {
    match used {
        Use::State(state) => change_state(ctx, id, state),
        Use::StateTwice(state) => {
            change_state(ctx, id, state);
            change_state(ctx, id, state);
        }
        Use::ThrowDice => ctx.send("ThrowDice", |w| {
            w.int(id);
        }),
        Use::CloseDice => ctx.send("DiceOff", |w| {
            w.int(id);
        }),
        Use::Nothing => {}
    }
}

pub fn state_of(state: &State, id: i32) -> i32 {
    state.furni.floor.get(&id).map_or(0, |furni| furni.object.data.state_number())
}

pub fn single_click(ctx: &mut Ctx, x: f32, y: f32) {
    let Some(&crate::engine::pick::Hit { target: Target::Furni(id), tag, .. }) = crate::modules::game_room::hit_at(ctx.state, x, y) else {
        return;
    };
    super::billboard::click(ctx, id);
    if let Some(state) = super::actions::logic_of(ctx.state, id).and_then(|logic| clicked(logic, tag)) {
        change_state(ctx, id, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_use_button_starts_a_clock_and_turns_a_score_off() {
        assert_eq!([COUNTER_CLOCK_LOGIC, HOCKEY_SCORE_LOGIC, FIREWORKS_LOGIC].map(state_when_used), [Some(1), Some(3), None]);
    }

    #[test]
    fn clocks_and_fireworks_read_the_button_under_the_pointer() {
        assert_eq!(double_clicked(COUNTER_CLOCK_LOGIC, SpriteTag::Reset, 0), Some(Use::State(2)));
        assert_eq!(double_clicked(COUNTER_CLOCK_LOGIC, SpriteTag::Plain, 0), Some(Use::State(1)));
        assert_eq!(double_clicked(FIREWORKS_LOGIC, SpriteTag::StartStop, 0), Some(Use::State(1)));
        assert_eq!(double_clicked(FIREWORKS_LOGIC, SpriteTag::Plain, 0), None);
    }

    #[test]
    fn dice_are_thrown_or_closed() {
        assert_eq!(double_clicked(DICE_LOGIC, SpriteTag::Plain, 0), Some(Use::ThrowDice));
        assert_eq!(double_clicked(DICE_LOGIC, SpriteTag::Activate, 4), Some(Use::ThrowDice));
        assert_eq!(double_clicked(DICE_LOGIC, SpriteTag::Deactivate, 4), Some(Use::CloseDice));
        assert_eq!(double_clicked(DICE_LOGIC, SpriteTag::Plain, 4), Some(Use::Nothing));
    }

    #[test]
    fn score_boards_count_with_single_clicks() {
        assert_eq!(
            (clicked(HOCKEY_SCORE_LOGIC, SpriteTag::Increase), clicked(HOCKEY_SCORE_LOGIC, SpriteTag::Decrease)),
            (Some(2), Some(1))
        );
        assert_eq!(clicked(HOCKEY_SCORE_LOGIC, SpriteTag::Off), None);
        assert_eq!(double_clicked(HOCKEY_SCORE_LOGIC, SpriteTag::Off, 0), Some(Use::State(3)));
        assert_eq!(double_clicked("furniture_basic", SpriteTag::Plain, 0), None);
    }
}
