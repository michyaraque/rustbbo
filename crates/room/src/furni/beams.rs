use crate::animation::Dice;

const FIRST_LAYER: usize = 2;
const LARGE_REACH: f64 = 31.0;
const SMALL_REACH: f64 = 15.0;
const SMALL_SCALE: i32 = 32;
const SPEEDS: [f64; 2] = [2.0, 1.0];
const START_SPREAD: f64 = 1.5;
const WAVE: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Beam {
    phase: f64,
    direction: f64,
    amplitude: f64,
    at: (f64, f64),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Beams {
    beams: Option<[Beam; 2]>,
    moving: bool,
}

fn amplitude(dice: &mut impl Dice) -> f64 {
    dice.unit() * 30.0 / 100.0 + 0.15
}

impl Beam {
    fn step(&mut self, speed: f64, scale: i32, dice: &mut impl Dice) {
        let (reach, pace) = if scale == SMALL_SCALE { (SMALL_REACH, 0.5) } else { (LARGE_REACH, 1.0) };
        let next = self.phase + self.direction * speed;
        if next.abs() >= reach {
            if self.direction > 0.0 {
                self.phase -= next - reach;
            } else {
                self.phase += -reach - next;
            }
            self.direction = -self.direction;
        }
        let height = (reach - self.phase.abs()) * self.amplitude;
        let wave = self.direction * (self.phase / WAVE).abs().sin() * height;
        let y = if self.direction > 0.0 { wave - height } else { wave + height };
        self.phase += self.direction * speed * pace;
        if y.trunc() == 0.0 {
            self.amplitude = amplitude(dice);
        }
        self.at = (self.phase, y);
    }
}

impl Beams {
    pub(super) fn step(&mut self, scale: i32, sprites: usize, dice: &mut impl Dice) {
        let reach = if scale == SMALL_SCALE { SMALL_REACH } else { LARGE_REACH };
        let beams = self.beams.get_or_insert_with(|| {
            let phases = [dice.unit() * reach * START_SPREAD, dice.unit() * reach * START_SPREAD];
            let amplitudes = [amplitude(dice), amplitude(dice)];
            [0, 1].map(|i| Beam { phase: phases[i], direction: [1.0, -1.0][i], amplitude: amplitudes[i], at: (0.0, 0.0) })
        });
        if sprites <= FIRST_LAYER + 1 {
            return;
        }
        self.moving = true;
        for (beam, speed) in beams.iter_mut().zip(SPEEDS) {
            beam.step(speed, scale, dice);
        }
    }

    pub(super) fn offset(&self, layer: usize) -> Option<(f64, f64)> {
        let beam = self.beams.as_ref().filter(|_| self.moving)?.get(layer.checked_sub(FIRST_LAYER)?)?;
        Some(beam.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Half;

    impl Dice for Half {
        fn unit(&mut self) -> f64 {
            0.5
        }
    }

    #[test]
    fn beams_sweep_inside_their_area_and_turn_at_its_edges() {
        let mut beams = Beams::default();
        beams.step(64, 0, &mut Half);
        assert_eq!(beams.offset(2), None, "the first update has no sprites yet");
        let mut turns = 0;
        let mut last = [0.0; 2];
        for _ in 0..200 {
            beams.step(64, 6, &mut Half);
            let (x, y) = beams.offset(2).unwrap();
            assert!(x.abs() <= LARGE_REACH + 2.0 && y.abs() <= LARGE_REACH);
            turns += usize::from((x - last[0]).signum() != (last[0] - last[1]).signum());
            last = [x, last[0]];
        }
        assert!(turns >= 5, "{turns} turns");
        assert_eq!((beams.offset(1), beams.offset(4)), (None, None));
    }
}
