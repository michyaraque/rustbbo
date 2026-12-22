use std::f64::consts::PI;

const MAX_ALWAYS_SEEN: usize = 4;
const FAINTEST: f64 = 0.25;
const UNSEEN: f64 = 0.05;
const SLOWEST: f64 = 0.05;
const PLAQUE_SPEED: f64 = 2.0;
const DIM: f64 = 0.4;
const BRIGHT_FROM: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub focus: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Carousel {
    total: usize,
    target: usize,
    plaque: Option<usize>,
    position: f64,
    speed: f64,
    backwards: bool,
    turns: i32,
    moving: bool,
}

impl Carousel {
    pub fn new(total: usize) -> Self {
        Self { total, plaque: Some(0), ..Self::default() }
    }

    pub fn target(&self) -> usize {
        self.target
    }

    pub fn plaque(&self) -> Option<usize> {
        self.plaque
    }

    pub fn moving(&self) -> bool {
        self.moving
    }

    fn navigate(&mut self, target: usize, backwards: bool) {
        self.target = target;
        self.backwards = backwards;
        if !self.moving {
            self.speed = 0.0;
            self.moving = true;
        }
    }

    pub fn go_to(&mut self, target: usize) {
        self.turns = 0;
        self.navigate(target, self.position > target as f64);
    }

    pub fn next(&mut self) {
        let following = self.moving && !self.backwards;
        self.navigate((self.target + 1) % self.total, false);
        self.turns = self.turns.max(0);
        let (target, total) = (self.target as f64, self.total as f64);
        if following && ((self.position > target - 1.0 && self.position < target) || (self.position > total - 1.0 && self.target == 0)) {
            self.turns += 1;
        }
    }

    pub fn previous(&mut self) {
        let following = self.moving && self.backwards;
        self.navigate((self.target + self.total - 1) % self.total, true);
        self.turns = self.turns.min(0);
        let target = self.target as f64;
        if following && self.position > target && self.position < target + 1.0 {
            self.turns -= 1;
        }
    }

    pub fn advance(&mut self, elapsed_ms: f64) {
        if !self.moving || self.total == 0 {
            self.moving = false;
            return;
        }
        let total = self.total as f64;
        let mut left = self.target as f64 - self.position;
        if left > 0.0 && self.backwards {
            left -= total;
        } else if left < 0.0 && !self.backwards {
            left += total;
        }
        if (!self.backwards && self.turns > 0) || (self.backwards && self.turns < 0) {
            left += f64::from(self.turns) * total;
        }
        let wanted = left.abs() * 2.0;
        let eased = if wanted > self.speed { self.speed * 0.95 + wanted * 0.05 } else { self.speed * 0.85 + wanted * 0.15 };
        self.speed = eased.max(SLOWEST);
        let step = self.speed * elapsed_ms.max(1.0) / 1000.0 * if self.backwards { -1.0 } else { 1.0 };
        if (!self.backwards && step > left) || (self.backwards && step < left) {
            self.moving = false;
            self.position = self.target as f64;
            self.turns = 0;
        } else {
            self.position += step;
            let lap = left % total;
            if self.turns > 0 && !self.backwards && step > lap {
                self.turns -= 1;
            } else if self.turns < 0 && self.backwards && step < lap {
                self.turns += 1;
            }
            if self.position > total {
                self.position -= total;
            } else if self.position < 0.0 {
                self.position += total;
            }
        }
        self.follow_plaque();
    }

    fn follow_plaque(&mut self) {
        if !self.moving {
            self.plaque = Some(self.target);
            return;
        }
        let shown = self.plaque.map_or(0.0, |index| self.place(index).focus);
        if self.plaque != Some(self.target) && shown == 0.0 {
            self.plaque = None;
        }
        let slow = self.speed < PLAQUE_SPEED.min(self.total as f64 - 1.0);
        if self.plaque != Some(self.target) && self.turns == 0 && slow && self.place(self.target).focus > shown {
            self.plaque = Some(self.target);
        }
    }

    pub fn focus(&self) -> f64 {
        if self.moving { self.plaque.map_or(0.0, |index| self.place(index).focus) } else { 1.0 }
    }

    pub fn spotlight(&self) -> f64 {
        let focus = self.focus();
        if focus > BRIGHT_FROM { DIM + (focus - BRIGHT_FROM) / (1.0 - BRIGHT_FROM) * (1.0 - DIM) } else { DIM }
    }

    pub fn place(&self, index: usize) -> Place {
        let total = self.total as f64;
        let offset = index as f64 - self.position;
        let nearest =
            [offset + total, offset - total].into_iter().fold(offset, |best, other| if other.abs() < best.abs() { other } else { best });
        let focus = if nearest.abs() < 0.5 { 1.0 - nearest.abs() * 2.0 } else { 0.0 };
        let angle = (180.0 + 90.0 * nearest).clamp(0.0, 360.0) * PI / 180.0;
        Place { x: 0.5 - 0.5 * angle.sin(), y: 0.5 - 0.5 * angle.cos(), focus }
    }

    pub fn blend(&self, index: usize) -> f64 {
        let depth = self.place(index).y;
        let seen = if self.total <= MAX_ALWAYS_SEEN {
            depth.max(FAINTEST)
        } else if depth < UNSEEN {
            0.0
        } else {
            depth
        };
        seen.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(carousel: &mut Carousel) {
        for _ in 0..2_000 {
            carousel.advance(16.0);
        }
    }

    #[test]
    fn the_chosen_item_ends_in_front() {
        let mut carousel = Carousel::new(5);
        carousel.next();
        assert!(carousel.moving());
        settle(&mut carousel);
        assert_eq!((carousel.target(), carousel.plaque(), carousel.moving()), (1, Some(1), false));
        let front = carousel.place(1);
        assert!((front.x - 0.5).abs() < 1e-9 && front.y > 0.999 && front.focus > 0.999);
        assert_eq!((carousel.focus(), carousel.spotlight(), carousel.blend(1)), (1.0, 1.0, 1.0));
    }

    #[test]
    fn going_back_from_the_first_item_shows_the_last() {
        let mut carousel = Carousel::new(3);
        carousel.previous();
        settle(&mut carousel);
        assert_eq!(carousel.plaque(), Some(2));
        carousel.go_to(0);
        settle(&mut carousel);
        assert_eq!(carousel.plaque(), Some(0));
    }

    #[test]
    fn few_items_never_vanish_behind() {
        assert_eq!(Carousel::new(4).blend(2), FAINTEST);
        assert_eq!(Carousel::new(6).blend(3), 0.0);
    }
}
