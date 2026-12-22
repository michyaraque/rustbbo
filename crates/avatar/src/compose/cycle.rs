use super::active::Active;
use super::{Composer, EFFECT_STATE, Inputs};
use crate::data::BodyPart;
use crate::param::Param;
use crate::pose::{EffectPose, HOLD, Pose};

const LONGEST: u32 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycle {
    clock: u32,
    actions: u32,
    effect: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Cyclic { clock: u32, actions: u32, effect: u32 },
    Endless { clock: u32, actions: u32, effect: u32 },
}

fn common_multiple(a: u32, b: usize) -> Option<u32> {
    let b = u32::try_from(b.max(1)).ok()?;
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (a / x).checked_mul(b).filter(|cycle| *cycle <= LONGEST)
}

impl Cycle {
    const STILL: Self = Self { clock: 1, actions: 1, effect: 1 };

    pub fn phase(cycle: Option<Self>, pose: &Pose) -> Phase {
        let effect_start = pose.effect.map_or(pose.counter, |effect| effect.start);
        let (since_actions, since_effect) = (pose.counter.checked_sub(pose.since), pose.counter.checked_sub(effect_start));
        match (cycle, since_actions, since_effect) {
            (Some(cycle), Some(actions), Some(effect)) => {
                Phase::Cyclic { clock: pose.counter % cycle.clock, actions: actions % cycle.actions, effect: effect % cycle.effect }
            }
            _ => Phase::Endless { clock: pose.counter, actions: pose.since, effect: effect_start },
        }
    }
}

pub fn timeless(pose: Pose) -> Pose {
    Pose { counter: 0, since: 0, effect: pose.effect.map(|effect| EffectPose { start: 0, ..effect }), ..pose }
}

impl Composer {
    pub(crate) fn cycle(&mut self, inputs: &Inputs, pose: Pose) -> Option<Cycle> {
        self.dynamic.clear();
        self.appended.clear();
        self.request_actions(inputs, pose);
        self.sort_actions(inputs);
        let default = inputs.actions.default_action();
        let assigned = self.assign_actions(inputs);
        let geometry = inputs.actions.def(assigned.main.or(default)?).geometry;
        let mut cycle = Cycle::STILL;
        for active in &self.actions {
            let Some(animation) = active.animation.map(|found| inputs.effects.at(found)) else { continue };
            let (moves, sprites) = (animation.frame_count(active.overriding.as_str()), animation.frame_count(""));
            if &*inputs.actions.def(active.action).state == EFFECT_STATE {
                cycle.effect = common_multiple(common_multiple(cycle.effect, moves)?, sprites)?;
            } else {
                cycle.actions = common_multiple(cycle.actions, moves)?;
                cycle.clock = common_multiple(cycle.clock, sprites)?;
            }
        }
        for part in BodyPart::ALL {
            let active = self.assigned[part.index()].map(|i| self.actions[i as usize]);
            let Some(active) = active.or_else(|| default.map(|action| Active::plain(action, Param::default()))) else { continue };
            if active.param.as_str() == HOLD {
                return None;
            }
            let def = inputs.actions.def(active.action);
            let frames = match (def.start_from_zero, &*def.state == EFFECT_STATE) {
                (false, _) => &mut cycle.clock,
                (true, false) => &mut cycle.actions,
                (true, true) => &mut cycle.effect,
            };
            let counted = active.animation.map_or(1, |found| inputs.effects.at(found).frame_count(active.overriding.as_str()));
            let holds = |kind| {
                inputs.geometry.has_item(geometry, part, kind) || self.dynamic.iter().any(|item| item.part == part && item.kind == kind)
            };
            for length in inputs.animations.cycles(&def.id, holds).chain([counted]) {
                *frames = common_multiple(*frames, length)?;
            }
        }
        Some(cycle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_join_every_length_and_give_up_when_they_get_too_long() {
        assert_eq!((common_multiple(4, 6), common_multiple(1, 0), common_multiple(5, 5)), (Some(12), Some(1), Some(5)));
        assert_eq!(common_multiple(LONGEST, 3), None);
    }

    #[test]
    fn a_phase_counts_the_actions_and_the_effect_from_their_own_start() {
        let cycle = Some(Cycle { clock: 4, actions: 3, effect: 5 });
        let pose = Pose { counter: 22, since: 15, effect: Some(EffectPose { id: 5, start: 13 }), ..Pose::default() };
        assert_eq!(Cycle::phase(cycle, &pose), Phase::Cyclic { clock: 2, actions: 1, effect: 4 });
        assert_eq!(Cycle::phase(None, &pose), Phase::Endless { clock: 22, actions: 15, effect: 13 });
        let ahead = Pose { since: 23, ..pose };
        assert_eq!(Cycle::phase(cycle, &ahead), Phase::Endless { clock: 22, actions: 23, effect: 13 });
    }
}
