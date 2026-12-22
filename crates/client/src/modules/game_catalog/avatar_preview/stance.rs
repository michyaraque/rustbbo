use glam::DVec3;

use crate::modules::game_avatar::{POSTURE_DEFAULT, POSTURE_WALK};

const DIRECTIONS: i32 = 8;
const DEFAULT_BODY: i32 = 2;
const DEFAULT_HEAD: i32 = 3;
const STANDING_SPOT: DVec3 = DVec3::new(2.0, 2.0, 0.0);
const SITTING_SPOT: DVec3 = DVec3::new(2.0, 2.0, 0.55);
const LAYING_SPOT: DVec3 = DVec3::new(1.0, 1.0, 0.8);
const LAYING_DIRECTIONS: [i32; 2] = [0, 2];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Action {
    #[default]
    Stand,
    Walk,
    Dance,
    Sit,
    Lay,
    Wave,
}

impl Action {
    fn next(self) -> Self {
        match self {
            Self::Stand => Self::Walk,
            Self::Walk => Self::Dance,
            Self::Dance => Self::Sit,
            Self::Sit => Self::Lay,
            Self::Lay => Self::Wave,
            Self::Wave => Self::Stand,
        }
    }

    fn faces(self, direction: i32) -> bool {
        let direction = direction.rem_euclid(DIRECTIONS);
        match self {
            Self::Sit => direction % 2 == 0,
            Self::Lay => LAYING_DIRECTIONS.contains(&direction),
            Self::Stand | Self::Walk | Self::Dance | Self::Wave => true,
        }
    }

    pub fn posture(self) -> &'static str {
        match self {
            Self::Walk => POSTURE_WALK,
            Self::Sit => "sit",
            Self::Lay => "lay",
            Self::Stand | Self::Dance | Self::Wave => POSTURE_DEFAULT,
        }
    }

    pub fn spot(self) -> DVec3 {
        match self {
            Self::Sit => SITTING_SPOT,
            Self::Lay => LAYING_SPOT,
            Self::Stand | Self::Walk | Self::Dance | Self::Wave => STANDING_SPOT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stance {
    pub action: Action,
    pub body: i32,
    pub head: i32,
}

impl Default for Stance {
    fn default() -> Self {
        Self { action: Action::Stand, body: DEFAULT_BODY, head: DEFAULT_HEAD }
    }
}

impl Stance {
    pub fn turn(&mut self, turn: Turn) {
        let step = match turn {
            Turn::Left => 1,
            Turn::Right => -1,
        };
        let step = match self.action {
            _ if self.action.faces(self.body + step) => step,
            Action::Lay if self.body == LAYING_DIRECTIONS[0] => LAYING_DIRECTIONS[1],
            Action::Lay => -self.body,
            _ => step * 2,
        };
        self.body = (self.body + step).rem_euclid(DIRECTIONS);
        self.head = self.body;
    }

    pub fn change_action(&mut self) {
        self.action = self.action.next();
        while !self.action.faces(self.body) {
            self.action = self.action.next();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cycle(body: i32) -> Vec<Action> {
        let mut stance = Stance { body, ..Stance::default() };
        std::iter::from_fn(|| {
            stance.change_action();
            (stance.action != Action::Stand).then_some(stance.action)
        })
        .collect()
    }

    #[test]
    fn the_actions_skip_the_ones_that_do_not_fit_the_direction() {
        assert_eq!(cycle(2), [Action::Walk, Action::Dance, Action::Sit, Action::Lay, Action::Wave]);
        assert_eq!(cycle(4), [Action::Walk, Action::Dance, Action::Sit, Action::Wave]);
        assert_eq!(cycle(3), [Action::Walk, Action::Dance, Action::Wave]);
    }

    #[test]
    fn turning_moves_the_head_with_the_body_and_respects_the_action() {
        let mut standing = Stance::default();
        standing.turn(Turn::Left);
        assert_eq!((standing.body, standing.head), (3, 3));
        let mut sitting = Stance { action: Action::Sit, body: 0, head: 0 };
        sitting.turn(Turn::Right);
        assert_eq!(sitting.body, 6);
        let mut laying = Stance { action: Action::Lay, ..Stance::default() };
        let directions = [Turn::Left, Turn::Left, Turn::Right, Turn::Right].map(|turn| {
            laying.turn(turn);
            laying.body
        });
        assert_eq!(directions, [0, 2, 0, 2]);
    }
}
