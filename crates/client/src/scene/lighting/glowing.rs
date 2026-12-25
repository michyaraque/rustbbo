use render::{Lamp, MOST_LAMPS};

use super::Owner;

const RISE_SECONDS: f32 = 0.22;
const FALL_SECONDS: f32 = 0.32;
const MOVE_SECONDS: f32 = 0.06;
const SAME_LAMP: f32 = 0.8;
const SETTLED: f32 = 0.004;
const MOST_KEPT: usize = MOST_LAMPS * 2;

pub fn eased(from: f32, to: f32, seconds: f32, dt: f32) -> f32 {
    let next = from + (to - from) * (1.0 - (-dt / seconds).exp());
    if (to - next).abs() < SETTLED { to } else { next }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub owner: Owner,
    pub lamp: Lamp,
}

#[derive(Debug, Clone, Copy)]
struct Glowing {
    owner: Owner,
    shown: Lamp,
    wanted: Lamp,
    is_wanted: bool,
}

#[derive(Default)]
pub struct Lamps {
    kept: Vec<Glowing>,
}

fn power(lamp: &Lamp) -> f32 {
    lamp.color.iter().sum::<f32>() * lamp.reach
}

fn apart(a: &Lamp, b: &Lamp) -> f32 {
    (0..3).map(|axis| (a.at[axis] - b.at[axis]).powi(2)).sum()
}

impl Lamps {
    pub fn forget(&mut self) {
        self.kept.clear();
    }

    pub fn is_dark(&self) -> bool {
        self.kept.is_empty()
    }

    fn same(&self, wanted: &Wanted) -> Option<usize> {
        let nearest = |is_same: &dyn Fn(&Glowing) -> bool| {
            let free = self.kept.iter().enumerate().filter(|(_, kept)| !kept.is_wanted && is_same(kept));
            free.map(|(index, kept)| (apart(&kept.shown, &wanted.lamp), index)).min_by(|(a, _), (b, _)| a.total_cmp(b))
        };
        let own = nearest(&|kept| kept.owner == wanted.owner);
        own.or_else(|| nearest(&|_| true).filter(|(away, _)| *away <= SAME_LAMP * SAME_LAMP)).map(|(_, index)| index)
    }

    pub fn follow(&mut self, wanted: &[Wanted], dt: f32, own: impl Fn(Owner) -> u8, out: &mut Vec<Lamp>) {
        self.kept.iter_mut().for_each(|kept| kept.is_wanted = false);
        for next in wanted {
            if let Some(index) = self.same(next) {
                let kept = &mut self.kept[index];
                if apart(&kept.shown, &next.lamp) > SAME_LAMP * SAME_LAMP {
                    kept.shown.at = next.lamp.at;
                }
                (kept.owner, kept.wanted, kept.is_wanted) = (next.owner, next.lamp, true);
            } else if self.kept.len() < MOST_KEPT {
                let shown = Lamp { color: [0.0; 3], ..next.lamp };
                self.kept.push(Glowing { owner: next.owner, shown, wanted: next.lamp, is_wanted: true });
            }
        }
        for Glowing { shown, wanted, is_wanted, .. } in &mut self.kept {
            let seconds = if *is_wanted { RISE_SECONDS } else { FALL_SECONDS };
            for (color, goal) in shown.color.iter_mut().zip(wanted.color) {
                *color = eased(*color, if *is_wanted { goal } else { 0.0 }, seconds, dt);
            }
            for (at, goal) in shown.at.iter_mut().zip(wanted.at) {
                *at = eased(*at, goal, MOVE_SECONDS, dt);
            }
            shown.reach = eased(shown.reach, wanted.reach, RISE_SECONDS, dt);
            shown.shade = eased(shown.shade, wanted.shade, RISE_SECONDS, dt);
        }
        self.kept.retain(|kept| kept.is_wanted || kept.shown.color != [0.0; 3]);
        let start = out.len();
        out.extend(self.kept.iter().map(|kept| Lamp { own: own(kept.owner), ..kept.shown }).filter(|lamp| lamp.color != [0.0; 3]));
        out[start..].sort_by(|a, b| power(b).total_cmp(&power(a)));
        out.truncate(MOST_LAMPS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::pick::Target;

    const LAMP: Lamp = Lamp { at: [1.0, 2.0, 1.0], reach: 4.0, color: [1.0, 0.5, 0.0], shade: 1.0, own: 0, opening: None };

    const LAMP_OF_FURNI: Wanted = Wanted { owner: Owner::Object(Target::Furni(7)), lamp: LAMP };

    fn after(lamps: &mut Lamps, wanted: &[Wanted], frames: usize) -> Vec<Lamp> {
        let mut out = Vec::new();
        for _ in 0..frames {
            out.clear();
            lamps.follow(wanted, 1.0 / 60.0, |_| 0, &mut out);
        }
        out
    }

    #[test]
    fn a_lamp_rises_and_falls_little_by_little() {
        let mut lamps = Lamps::default();
        let first = after(&mut lamps, &[LAMP_OF_FURNI], 1)[0].color[0];
        assert!((0.01..0.2).contains(&first), "{first}");
        assert_eq!(after(&mut lamps, &[LAMP_OF_FURNI], 240), [LAMP]);
        let falling = after(&mut lamps, &[], 6)[0].color[0];
        assert!((0.5..0.95).contains(&falling), "{falling}");
        assert!(after(&mut lamps, &[], 400).is_empty() && lamps.is_dark());
    }

    #[test]
    fn a_lamp_that_is_carried_leaves_nothing_behind() {
        let mut lamps = Lamps::default();
        after(&mut lamps, &[LAMP_OF_FURNI], 240);
        let carried = Lamp { at: [9.0, 6.0, 1.0], ..LAMP };
        assert_eq!(after(&mut lamps, &[Wanted { lamp: carried, ..LAMP_OF_FURNI }], 1), [carried]);
    }

    #[test]
    fn a_light_that_changes_its_owner_in_the_same_place_does_not_blink() {
        let mut lamps = Lamps::default();
        after(&mut lamps, &[LAMP_OF_FURNI], 240);
        let other = Wanted { owner: Owner::Object(Target::Furni(8)), lamp: Lamp { at: [1.3, 2.0, 1.0], ..LAMP } };
        let shown = after(&mut lamps, &[other], 2);
        assert!(shown.len() == 1 && shown[0].color == LAMP.color && (1.0..1.3).contains(&shown[0].at[0]), "{shown:?}");
    }
}
