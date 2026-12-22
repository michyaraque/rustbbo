use proto::messages::CommunityGoal;

const LEVEL_FRAMES: [i32; 4] = [0, 8, 16, 23];
const VERSUS_LEVELS: [i32; 7] = [-3, -2, -1, 0, 1, 2, 3];
const VERSUS_FRAMES: [f64; 7] = [0.0, 0.0, 4.75, 11.5, 16.25, 23.0, 23.0];
const DELAY: f64 = 1.5;
const BUILDUP: f64 = 1.0;
const ROUNDING: f64 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalMode {
    Levels,
    Versus,
    Vote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Meter {
    pub frame: i32,
    pub levels: usize,
}

fn round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

fn level_frame(goal: &CommunityGoal) -> i32 {
    let level = goal.achieved_level.max(0) as usize;
    match (LEVEL_FRAMES.get(level), LEVEL_FRAMES.get(level + 1)) {
        (Some(base), Some(next)) => {
            let span = f64::from(next - base) + ROUNDING;
            base + (f64::from(goal.percent_towards_next_level) * span / 100.0).floor() as i32
        }
        _ => LEVEL_FRAMES[LEVEL_FRAMES.len() - 1],
    }
}

fn versus_frame(goal: &CommunityGoal) -> i32 {
    let last = VERSUS_LEVELS.len() - 1;
    if goal.achieved_level <= VERSUS_LEVELS[0] {
        return round(VERSUS_FRAMES[0]);
    }
    let Some(at) = VERSUS_LEVELS[..last].iter().position(|level| *level == goal.achieved_level) else { return round(VERSUS_FRAMES[last]) };
    let (towards, side) = if goal.score_until_next_level < 0 { (at - 1, -1.0) } else { (at + 1, 1.0) };
    let span = (VERSUS_FRAMES[towards] - VERSUS_FRAMES[at]).abs();
    round(VERSUS_FRAMES[at] + f64::from(goal.percent_towards_next_level) / 100.0 * span * side)
}

impl GoalMode {
    pub fn meter(self, goal: &CommunityGoal, elapsed: f64) -> Option<Meter> {
        if self != Self::Levels {
            return Some(Meter { frame: versus_frame(goal), levels: 0 });
        }
        let buildup = ((elapsed - DELAY) / BUILDUP).min(1.0);
        if buildup <= 0.0 {
            return None;
        }
        let frame = (f64::from(level_frame(goal)) * buildup).floor() as i32;
        Some(Meter { frame, levels: LEVEL_FRAMES[1..].iter().filter(|base| frame >= **base).count() })
    }

    pub fn is_settled(self, elapsed: f64) -> bool {
        self != Self::Levels || elapsed >= DELAY + BUILDUP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(level: i32, percent: i32, until_next: i32) -> CommunityGoal {
        CommunityGoal {
            achieved_level: level,
            percent_towards_next_level: percent,
            score_until_next_level: until_next,
            ..CommunityGoal::default()
        }
    }

    #[test]
    fn the_needle_waits_and_then_climbs_through_the_levels() {
        let goal = goal(1, 50, 10);
        assert_eq!(GoalMode::Levels.meter(&goal, 1.0), None);
        assert_eq!(GoalMode::Levels.meter(&goal, 2.0), Some(Meter { frame: 6, levels: 0 }));
        assert_eq!(GoalMode::Levels.meter(&goal, 9.0), Some(Meter { frame: 12, levels: 1 }));
        assert!(GoalMode::Levels.is_settled(2.5));
        assert_eq!(GoalMode::Levels.meter(&self::goal(3, 0, 0), 9.0), Some(Meter { frame: 23, levels: 3 }));
        assert_eq!(GoalMode::Levels.meter(&self::goal(0, 100, 0), 9.0), Some(Meter { frame: 8, levels: 1 }));
    }

    #[test]
    fn a_versus_goal_leans_towards_the_leading_side() {
        let frame =
            |level: i32, percent: i32, until_next: i32| GoalMode::Vote.meter(&goal(level, percent, until_next), 0.0).map(|m| m.frame);
        assert_eq!(frame(0, 0, 5), Some(12));
        assert_eq!(frame(0, 100, 5), Some(16));
        assert_eq!(frame(0, 100, -5), Some(5));
        assert_eq!(frame(-3, 0, 5), Some(0));
        assert_eq!(frame(3, 0, 5), Some(23));
    }
}
