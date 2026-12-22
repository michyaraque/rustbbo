use super::bubbles::BUBBLE_DEPTH;
use super::{Avatar, Sprite};

const IDLE_LEFT: [[&str; 2]; 2] =
    [["user_idle_left_1_png", "user_idle_left_1_small_png"], ["user_idle_left_2_png", "user_idle_left_2_small_png"]];

const IDLE_RIGHT: [[&str; 2]; 2] =
    [["user_idle_right_1_png", "user_idle_right_1_small_png"], ["user_idle_right_2_png", "user_idle_right_2_small_png"]];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdleState {
    Delay,
    FrameA,
    FrameB,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct IdleZ {
    start: f64,
    state: IdleState,
    asset: Option<&'static str>,
}

impl IdleZ {
    const DELAY_MS: f64 = 2000.0;
    const FRAME_MS: f64 = 2000.0;

    pub(super) fn new(now: f64) -> Self {
        Self { start: now, state: IdleState::Delay, asset: None }
    }

    fn facing_right(avatar: Avatar) -> bool {
        matches!(avatar.angle, 135 | 180 | 225 | 270)
    }

    fn frame(avatar: Avatar, frame: usize) -> &'static str {
        let side = if Self::facing_right(avatar) { IDLE_RIGHT } else { IDLE_LEFT };
        avatar.pick(side[frame - 1])
    }

    pub(super) fn animate(&mut self, s: &mut Sprite, avatar: Avatar, now: f64) -> bool {
        let next = match self.state {
            IdleState::Delay if now - self.start >= Self::DELAY_MS => Some((IdleState::FrameA, 1)),
            _ => None,
        };
        self.advance(next, avatar, now);
        let next = match self.state {
            IdleState::FrameA if now - self.start >= Self::FRAME_MS => Some((IdleState::FrameB, 2)),
            _ => None,
        };
        self.advance(next, avatar, now);
        let next = match self.state {
            IdleState::FrameB if now - self.start >= Self::FRAME_MS => Some((IdleState::FrameA, 1)),
            _ => None,
        };
        self.advance(next, avatar, now);
        match self.asset {
            Some(asset) => {
                s.asset = Some(asset);
                s.alpha = 255.0;
                s.visible = true;
            }
            None => s.visible = false,
        }
        false
    }

    fn advance(&mut self, next: Option<(IdleState, usize)>, avatar: Avatar, now: f64) {
        if let Some((state, frame)) = next {
            self.state = state;
            self.start = now;
            self.asset = Some(Self::frame(avatar, frame));
        }
    }

    pub(super) fn update(&mut self, s: &mut Sprite, avatar: Avatar) {
        let asset = Self::frame(avatar, if self.state == IdleState::FrameA { 1 } else { 2 });
        self.asset = Some(asset);
        let right = Self::facing_right(avatar);
        let (x, y) = match (avatar.small(), right) {
            (true, true) => (10.0, -38.0),
            (true, false) => (-16.0, -38.0),
            (false, true) => (22.0, -70.0),
            (false, false) => (-30.0, -70.0),
        };
        let unit = avatar.unit();
        s.asset = Some(asset);
        s.x = x;
        s.y = y + avatar.lift(unit - 0.3 * unit);
        s.depth = BUBBLE_DEPTH;
        s.alpha = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{LARGE, run};
    use super::super::{Additions, Model};
    use super::*;

    #[test]
    fn idle_z_waits_then_alternates_its_frames_by_facing() {
        let mut a = Additions::default();
        let model = Model { sleeping: true, ..Model::default() };
        run(&mut a, model, 1, 0.0, 100.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y, s.alpha), (Some("user_idle_right_2_png"), 22.0, -70.0, 255.0));
        run(&mut a, model, 1, 112.0, 2100.0);
        assert_eq!(a.sprites().next().unwrap().asset, Some("user_idle_right_1_png"));
        run(&mut a, model, 1, 2116.0, 4120.0);
        assert_eq!(a.sprites().next().unwrap().asset, Some("user_idle_right_2_png"));
        let left = Avatar { angle: 45, ..LARGE };
        a.frame(model, 2, left, 4200.0);
        assert_eq!(a.sprites().next().unwrap().x, -30.0);
    }
}
