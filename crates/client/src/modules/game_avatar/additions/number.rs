use super::{Avatar, SMALL_LIMIT, Sprite};

const NUMBER_DEPTH: f64 = -0.01;

const NUMBERS: [[&str; 2]; 5] = [
    ["number_1_png", "number_1_small_png"],
    ["number_2_png", "number_2_small_png"],
    ["number_3_png", "number_3_small_png"],
    ["number_4_png", "number_4_small_png"],
    ["number_5_png", "number_5_small_png"],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NumberBubble {
    number: i32,
    scale: i32,
    asset: Option<&'static str>,
    fade: i8,
    moving: bool,
    counter: u32,
}

impl NumberBubble {
    pub(super) fn new(number: i32) -> Self {
        Self { number, scale: 64, asset: None, fade: 0, moving: false, counter: 0 }
    }

    fn asset(number: i32, avatar: Avatar) -> Option<&'static str> {
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        NUMBERS.get(index).map(|n| avatar.pick(*n))
    }

    pub(super) fn update(&mut self, s: &mut Sprite, avatar: Avatar) {
        self.scale = avatar.scale;
        if self.number > 0 {
            let (x, y) = if avatar.small() { (-6.0, -52.0) } else { (-8.0, -105.0) };
            self.asset = Self::asset(self.number, avatar);
            match self.asset {
                Some(asset) => {
                    s.visible = true;
                    s.asset = Some(asset);
                    s.x = x;
                    s.y = y + avatar.lift(avatar.unit());
                    s.depth = NUMBER_DEPTH;
                    self.fade = 1;
                    self.moving = true;
                    self.counter = 0;
                    s.alpha = 0.0;
                }
                None => s.visible = false,
            }
            return;
        }
        if s.visible {
            self.fade = -1;
        }
    }

    pub(super) fn animate(&mut self, s: &mut Sprite) -> bool {
        if let Some(asset) = self.asset {
            s.asset = Some(asset);
        }
        let small = self.scale < SMALL_LIMIT;
        let mut alpha = s.alpha;
        let mut moved = false;
        if self.moving {
            self.counter += 1;
            if self.counter < 10 {
                return false;
            }
            if self.fade < 0 {
                s.y -= if small { 2.0 } else { 4.0 };
            } else if self.counter.is_multiple_of(if small { 8 } else { 4 }) {
                s.y -= 1.0;
                moved = true;
            }
        }
        match self.fade {
            1.. => {
                if alpha < 255.0 {
                    alpha += 32.0;
                }
                if alpha >= 255.0 {
                    alpha = 255.0;
                    self.fade = 0;
                }
                s.alpha = alpha;
                true
            }
            ..0 => {
                if alpha >= 0.0 {
                    alpha -= 32.0;
                }
                if alpha <= 0.0 {
                    self.fade = 0;
                    self.moving = false;
                    alpha = 0.0;
                    s.visible = false;
                }
                s.alpha = alpha;
                true
            }
            0 => moved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::LARGE;
    use super::super::{Additions, Model, TICK_MS};
    use super::*;

    #[test]
    fn number_appears_after_ten_ticks_and_rises() {
        let mut a = Additions::default();
        let model = Model { number: 3, ..Model::default() };
        a.frame(model, 1, LARGE, 0.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y, s.alpha), (Some("number_3_png"), -8.0, -105.0, 0.0));
        let mut b = a;
        for tick in 1..=8 {
            b.frame(model, 1, LARGE, tick as f64 * TICK_MS);
        }
        assert_eq!(b.sprites().next().unwrap().alpha, 0.0);
        b.frame(model, 1, LARGE, 9.0 * TICK_MS);
        assert_eq!(b.sprites().next().unwrap().alpha, 32.0);
        for tick in 10..=20 {
            b.frame(model, 1, LARGE, tick as f64 * TICK_MS);
        }
        let s = *b.sprites().next().unwrap();
        assert_eq!((s.alpha, s.y), (255.0, -108.0));
        a.frame(Model::default(), 2, LARGE, 30.0 * TICK_MS);
        assert_eq!(a.sprites().count(), 0);
        assert_eq!(NumberBubble::asset(6, LARGE), None);
    }
}
