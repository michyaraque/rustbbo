use ui::animation::Tween;
use ui::animation::easing::{Easing, lerp};

use super::place::Section;

const STEPS: [(f64, f64); 6] = [(1.0, 0.35), (0.2, 0.45), (1.0, 0.35), (0.2, 0.45), (1.0, 0.35), (0.0, 1.6)];
const PLAIN: u32 = 0xE3E3E3;
const LIT: u32 = 0xFFDF8C;

pub struct Spotlight {
    pub section: Section,
    step: usize,
    tween: Tween,
    is_found: bool,
    pub color: u32,
}

fn toward(from: f64, (to, seconds): (f64, f64)) -> Tween {
    Tween::new(from, to, seconds).with_easing(Easing::EaseInOut)
}

fn mixed(amount: f64) -> u32 {
    let channel = |shift: u32| lerp(f64::from(PLAIN >> shift & 0xFF), f64::from(LIT >> shift & 0xFF), amount).round() as u32;
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

impl Spotlight {
    pub fn on(section: Section) -> Self {
        Self { section, step: 0, tween: toward(0.0, STEPS[0]), is_found: false, color: PLAIN }
    }

    pub fn is_new(&mut self) -> bool {
        !std::mem::replace(&mut self.is_found, true)
    }

    pub fn is_over(&self) -> bool {
        self.step == STEPS.len()
    }

    pub fn advance(&mut self, dt: f32) {
        let (amount, is_there) = self.tween.advance(f64::from(dt));
        self.color = mixed(amount);
        if is_there {
            self.step += 1;
            if let Some(&next) = STEPS.get(self.step) {
                self.tween = toward(amount, next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_glows_three_times_and_leaves_the_row_as_it_was() {
        let (mut spotlight, mut shown) = (Spotlight::on(Section::Lighting), Vec::new());
        while !spotlight.is_over() {
            spotlight.advance(1.0 / 60.0);
            shown.push(spotlight.color);
        }
        let peaks = shown.windows(2).filter(|pair| pair[0] != LIT && pair[1] == LIT).count();
        assert_eq!((peaks, shown.last()), (3, Some(&PLAIN)));
        assert!((180..360).contains(&shown.len()), "{}", shown.len());
    }
}
