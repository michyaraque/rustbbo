use ahash::AHashSet;
use render::{Caster, Lamp, MOST_CASTERS, Shape};

use crate::engine::pick::Target;

const KNOWN_SHARE: f32 = 0.8;
const UNIT_SHARE: f32 = 0.4;
const FARTHEST: f32 = 1.1;

#[derive(Debug, Clone, Copy)]
struct Candidate {
    target: Target,
    caster: Caster,
}

#[derive(Default)]
pub struct Casters {
    candidates: Vec<Candidate>,
    numbers: Vec<u8>,
    chosen: Vec<Caster>,
    owners: Vec<Target>,
    before: AHashSet<Target>,
    lamps: Vec<Lamp>,
}

fn nearness(caster: &Caster, lamps: &[Lamp]) -> f32 {
    let away = |lamp: &Lamp| (caster.at[0] - lamp.at[0]).hypot(caster.at[1] - lamp.at[1]) / lamp.reach.max(0.1);
    lamps.iter().map(away).fold(f32::MAX, f32::min)
}

impl Casters {
    pub fn clear(&mut self) {
        self.candidates.clear();
        self.numbers.clear();
        self.chosen.clear();
        self.owners.clear();
    }

    pub fn offer(&mut self, target: Target, caster: Caster) -> u16 {
        self.candidates.push(Candidate { target, caster });
        self.candidates.len() as u16
    }

    pub fn choose(&mut self) {
        let mut scored: Vec<(f32, usize)> = Vec::with_capacity(self.candidates.len());
        for (index, Candidate { target, caster }) in self.candidates.iter().enumerate() {
            let near = if caster.shape != Shape::Body { 0.0 } else { nearness(caster, &self.lamps) };
            if near > FARTHEST {
                continue;
            }
            let known = if self.before.contains(target) { KNOWN_SHARE } else { 1.0 };
            let kind = if matches!(target, Target::Unit(_)) { UNIT_SHARE } else { 1.0 };
            scored.push((near * known * kind, index));
        }
        scored.sort_by(|(a, x), (b, y)| a.total_cmp(b).then(x.cmp(y)));
        scored.truncate(MOST_CASTERS);
        self.numbers.resize(self.candidates.len(), 0);
        self.before.clear();
        for (number, (_, index)) in (1..).zip(scored) {
            let Candidate { target, caster } = self.candidates[index];
            self.numbers[index] = number;
            self.chosen.push(caster);
            self.owners.push(target);
            self.before.insert(target);
        }
    }

    pub fn remember(&mut self, lamps: &[Lamp]) {
        self.lamps.clear();
        self.lamps.extend(lamps.iter().filter(|lamp| lamp.shade > 0.0));
    }

    pub fn number(&self, offered: u16) -> u8 {
        usize::from(offered).checked_sub(1).and_then(|index| self.numbers.get(index)).copied().unwrap_or(0)
    }

    pub fn number_of(&self, target: Target) -> u8 {
        self.owners.iter().position(|owner| *owner == target).map_or(0, |index| index as u8 + 1)
    }

    pub fn chosen(&self) -> &[Caster] {
        &self.chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(x: f32) -> Caster {
        Caster { at: [x, 0.0, 0.0], half_width: 0.3, shape: Shape::Body }
    }

    #[test]
    fn only_what_is_near_a_light_casts_its_outline() {
        let mut casters = Casters::default();
        casters.remember(&[Lamp { at: [0.0; 3], reach: 5.0, color: [1.0; 3], shade: 1.0, own: 0, opening: None }]);
        let (near, far) = (casters.offer(Target::Furni(1), body(2.0)), casters.offer(Target::Furni(2), body(40.0)));
        casters.choose();
        assert_eq!((casters.number(near), casters.number(far), casters.number(0)), (1, 0, 0));
        assert_eq!((casters.chosen().len(), casters.number_of(Target::Furni(1)), casters.number_of(Target::Furni(2))), (1, 1, 0));
    }

    #[test]
    fn users_go_before_furni_when_there_is_no_room_for_all() {
        let mut casters = Casters::default();
        casters.remember(&[Lamp { at: [0.0; 3], reach: 5.0, color: [1.0; 3], shade: 1.0, own: 0, opening: None }]);
        for id in 0..200 {
            casters.offer(Target::Furni(id), body(1.5));
        }
        let user = casters.offer(Target::Unit(1), body(3.0));
        casters.choose();
        assert!(casters.number(user) > 0 && casters.chosen().len() == MOST_CASTERS);
    }
}
