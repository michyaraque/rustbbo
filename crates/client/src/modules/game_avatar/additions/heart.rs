use super::bubbles::BUBBLE_DEPTH;
use super::{Avatar, SMALL_LIMIT, Sprite};

const BLOW_KISS: [&str; 2] = ["user_blowkiss_png", "user_blowkiss_small_png"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeartState {
    Delay,
    FadeIn,
    Float,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Heart {
    start: f64,
    state: HeartState,
    delta: f64,
    offset_y: f64,
    scale: i32,
    asset: Option<&'static str>,
}

impl Heart {
    const DELAY_MS: f64 = 300.0;

    pub(super) fn new(now: f64) -> Self {
        Self { start: now, state: HeartState::Delay, delta: 0.0, offset_y: 0.0, scale: 64, asset: None }
    }

    pub(super) fn animate(&mut self, s: &mut Sprite, now: f64) -> bool {
        if let Some(asset) = self.asset {
            s.asset = Some(asset);
        }
        match self.state {
            HeartState::Delay => {
                if now - self.start < Self::DELAY_MS {
                    return false;
                }
                self.state = HeartState::FadeIn;
                s.alpha = 0.0;
                s.visible = true;
                self.delta = 0.0;
                true
            }
            HeartState::FadeIn => {
                self.delta += 0.1;
                s.y = self.offset_y;
                s.alpha = self.delta.powf(0.9) * 255.0;
                if self.delta >= 1.0 {
                    self.delta = 0.0;
                    s.alpha = 255.0;
                    self.state = HeartState::Float;
                }
                true
            }
            HeartState::Float => {
                let eased = self.delta.powf(0.9);
                self.delta += 0.05;
                let rise = if self.scale < SMALL_LIMIT { -30.0 } else { -40.0 };
                s.y = self.offset_y + if self.delta < 1.0 { eased } else { 1.0 } * rise;
                s.alpha = (1.0 - eased) * 255.0;
                if s.alpha <= 0.0 {
                    s.visible = false;
                    self.state = HeartState::Complete;
                }
                true
            }
            HeartState::Complete => false,
        }
    }

    pub(super) fn update(&mut self, s: &mut Sprite, avatar: Avatar, now: f64) {
        self.scale = avatar.scale;
        self.asset = Some(avatar.pick(BLOW_KISS));
        let side = match avatar.angle {
            90 | 270 => 0,
            135 | 180 | 225 => 1,
            _ => -1,
        };
        let x = match (avatar.small(), side) {
            (true, 0) => 0.0,
            (true, 1) => 6.0,
            (true, _) => -6.0,
            (false, 0) => -3.0,
            (false, 1) => 22.0,
            (false, _) => -30.0,
        };
        self.offset_y = if avatar.small() { -38.0 } else { -70.0 } + avatar.lift(avatar.unit());
        s.asset = self.asset;
        s.x = x;
        s.y = self.offset_y;
        s.depth = BUBBLE_DEPTH;
        s.alpha = 0.0;
        let delta = self.delta;
        self.animate(s, now);
        self.delta = delta;
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{LARGE, run};
    use super::super::{Additions, BLOW, Model};

    #[test]
    fn heart_fades_in_and_floats_away() {
        let mut a = Additions::default();
        let model = Model { expression: BLOW, ..Model::default() };
        run(&mut a, model, 1, 0.0, 290.0);
        assert_eq!(a.sprites().next().unwrap().alpha, 0.0);
        let mut peak = 0.0f64;
        let mut highest = 0.0f64;
        let mut now = 300.0;
        while now < 2200.0 {
            a.frame(model, 1, LARGE, now);
            let s = *a.sprites().next().unwrap();
            peak = peak.max(s.alpha);
            highest = highest.min(s.y);
            now += 16.0;
        }
        let s = *a.sprites().next().unwrap();
        assert_eq!((peak, s.x, s.visible), (255.0, 22.0, false));
        assert!(highest < -100.0);
    }
}
