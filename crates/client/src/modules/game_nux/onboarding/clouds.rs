use render::{DrawList, Quad};

use super::art::{CLOUDS_ALT, CLOUDS_DOWN, CLOUDS_LEFT, CLOUDS_RIGHT, Picture};
use crate::engine::assets::AssetStore;

const TICK: f64 = 0.08;
const TICKS: u32 = 9;
const SPEEDS: [f64; 8] = [-9.0, -8.0, -5.0, -3.0, 3.0, 5.0, 8.0, 9.0];
const DOWN: (f64, f64) = (75.0, 140.0);
const LEFT: (f64, f64) = (30.0, 115.0);
const RIGHT: (f64, f64) = (85.0, 110.0);
const DOWN_BOOST: f64 = 1.3;
const DRIFT: f64 = 10.0;
const DRIFT_SPREAD: f64 = 5.0;

#[derive(Debug, Clone, Copy)]
struct Cloud {
    picture: Picture,
    at: (f64, f64),
}

pub struct Clouds {
    down: Cloud,
    left: Cloud,
    right: Cloud,
    speed: f64,
    waited: f64,
    ticks: u32,
}

fn frame(tick: u32) -> usize {
    match tick {
        0..=2 => 0,
        3..=4 => 1,
        5..=6 => 2,
        _ => 3,
    }
}

impl Clouds {
    pub fn start(dice: f64) -> Self {
        let cloud = |pictures: [Picture; 4], at| Cloud { picture: pictures[0], at };
        let speed = SPEEDS[((dice * (SPEEDS.len() - 1) as f64).round() as usize).min(SPEEDS.len() - 1)];
        Self {
            down: cloud(CLOUDS_DOWN, DOWN),
            left: cloud(CLOUDS_LEFT, LEFT),
            right: cloud(CLOUDS_RIGHT, RIGHT),
            speed,
            waited: 0.0,
            ticks: 0,
        }
    }

    fn step(&mut self, mut dice: impl FnMut() -> f64) {
        let shown = frame(self.ticks);
        let swapped = (dice() * 10.0).round() as i32 % 2 != 0;
        let (down, right) = if swapped { (CLOUDS_DOWN, CLOUDS_ALT) } else { (CLOUDS_ALT, CLOUDS_RIGHT) };
        self.down.picture = down[shown];
        self.left.picture = CLOUDS_LEFT[shown];
        self.right.picture = right[shown];
        self.right.at.0 += DRIFT + dice() * DRIFT_SPREAD;
        self.right.at.1 -= self.speed;
        self.left.at.0 -= DRIFT + dice() * DRIFT_SPREAD;
        self.left.at.1 -= self.speed;
        self.down.at.1 += self.speed * DOWN_BOOST;
    }

    pub fn advance(&mut self, dt: f64, mut dice: impl FnMut() -> f64) {
        self.waited += dt;
        while self.waited >= TICK && !self.is_over() {
            self.waited -= TICK;
            self.ticks += 1;
            if !self.is_over() {
                self.step(&mut dice);
            }
        }
    }

    pub fn is_over(&self) -> bool {
        self.ticks >= TICKS
    }

    pub fn draw(&self, out: &mut DrawList, assets: &AssetStore, (x, y): (f32, f32)) {
        for cloud in [self.down, self.left, self.right] {
            if let Some(tex) = cloud.picture.texture(assets) {
                out.push(Quad::sprite(tex, x + cloud.at.0.round() as f32, y + cloud.at.1.round() as f32, false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_drift_apart_and_vanish_after_nine_ticks() {
        let mut clouds = Clouds::start(0.0);
        clouds.advance(0.2, || 0.0);
        assert_eq!((clouds.left.at, clouds.right.at), ((10.0, 133.0), (105.0, 128.0)));
        assert!((clouds.down.at.1 - (140.0 - 2.0 * 9.0 * 1.3)).abs() < 1e-9);
        assert!(!clouds.is_over());
        clouds.advance(0.6, || 0.0);
        assert!(clouds.is_over());
    }

    #[test]
    fn frames_change_every_two_ticks() {
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8].map(frame), [0, 0, 1, 1, 2, 2, 3, 3]);
    }
}
