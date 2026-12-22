use super::random::Random;

const MIN_ANGLE: f64 = -88.0;
const MAX_ANGLE: f64 = 88.0;
const FINISH_ANGLE: f64 = 82.0;
const FINAL_STEP_ANGLE: f64 = 68.0;
const ANGLE_BUFFER: f64 = 5.0;
const BIAS_PER_MS: f64 = 8e-5;
const BASE_BIAS: f64 = 0.35;
const FIRST_BIAS: f64 = 0.2;
const RESET_MS: f64 = 250.0;
const SHAKE_INTERVAL_MS: f64 = 50.0;
const SHAKE_PIXELS: i32 = 3;
const MIN_ACTIVE_MS: f64 = 3000.0;
const FINAL_STEP_LEAD_MS: f64 = 300.0;
const WILD_SHAKE_PIXELS: i32 = 24;
const WILD_STEP: f64 = 70.0;
const WILD_STEP_MS: f64 = 20.0;
const WILD_TOTAL_MS: f64 = 5000.0;
const STEP_MS: (i32, i32) = (400, 200);
const STEP_ANGLE: (i32, i32) = (20, 55);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Temper {
    Calm,
    Wild,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    from: f64,
    to: f64,
    begun: f64,
    lasts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    Still,
    Running { since: f64, temper: Temper },
    Resetting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Going,
    Finished,
}

#[derive(Debug)]
pub struct Animator {
    motion: Motion,
    step: Step,
    shaken_at: f64,
    pub angle: f64,
    pub shake: (i32, i32),
}

impl Default for Animator {
    fn default() -> Self {
        Self { motion: Motion::Still, step: Step { from: 0.0, to: 0.0, begun: 0.0, lasts: 1.0 }, shaken_at: 0.0, angle: 0.0, shake: (0, 0) }
    }
}

impl Animator {
    pub fn is_busy(&self) -> bool {
        matches!(self.motion, Motion::Running { .. })
    }

    pub fn start(&mut self, temper: Temper, now: f64, random: &mut Random) {
        self.motion = Motion::Running { since: now, temper };
        self.angle = 0.0;
        self.shake = (0, 0);
        self.next_step(now, FIRST_BIAS, random);
    }

    pub fn stop(&mut self) {
        self.motion = Motion::Still;
        self.shake = (0, 0);
    }

    pub fn reset(&mut self, now: f64) {
        self.angle %= 360.0;
        self.shake = (0, 0);
        self.motion = Motion::Resetting;
        self.step = Step { from: self.angle, to: 0.0, begun: now, lasts: RESET_MS };
    }

    fn next_step(&mut self, now: f64, bias: f64, random: &mut Random) {
        let Motion::Running { since, temper } = self.motion else { return };
        let from = self.angle;
        let (to, lasts) = match temper {
            Temper::Wild => (from - WILD_STEP, WILD_STEP_MS),
            Temper::Calm => {
                let last = from >= FINAL_STEP_ANGLE && now - since > MIN_ACTIVE_MS - FINAL_STEP_LEAD_MS;
                let back = if from <= MIN_ANGLE + ANGLE_BUFFER {
                    false
                } else if from >= MAX_ANGLE - ANGLE_BUFFER {
                    true
                } else {
                    random.unit() > bias
                };
                let size = f64::from(random.between(STEP_ANGLE.0, STEP_ANGLE.1));
                let to = if last { MAX_ANGLE } else { (from + if back { -size } else { size }).clamp(MIN_ANGLE, MAX_ANGLE) };
                (to, f64::from(random.between(STEP_MS.0, STEP_MS.1)))
            }
        };
        self.step = Step { from, to, begun: now, lasts };
    }

    pub fn tick(&mut self, now: f64, random: &mut Random) -> Tick {
        if self.motion == Motion::Still {
            return Tick::Going;
        }
        let elapsed = now - self.step.begun;
        self.angle = self.step.from + (self.step.to - self.step.from) * (elapsed / self.step.lasts).clamp(0.0, 1.0);
        let Motion::Running { since, temper } = self.motion else {
            if elapsed >= self.step.lasts {
                self.motion = Motion::Still;
            }
            return Tick::Going;
        };
        if now >= self.shaken_at + SHAKE_INTERVAL_MS {
            self.shaken_at = now;
            let reach = if temper == Temper::Wild { WILD_SHAKE_PIXELS } else { SHAKE_PIXELS };
            self.shake = (random.between(-reach, reach), random.between(-reach, reach));
        }
        if elapsed < self.step.lasts {
            return Tick::Going;
        }
        let running = now - since;
        let over = match temper {
            Temper::Calm => self.angle >= FINISH_ANGLE && running > MIN_ACTIVE_MS,
            Temper::Wild => running > WILD_TOTAL_MS,
        };
        if over {
            self.stop();
            return Tick::Finished;
        }
        self.next_step(now, BASE_BIAS + running * BIAS_PER_MS, random);
        Tick::Going
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(temper: Temper) -> (f64, Animator) {
        let (mut animator, mut random) = (Animator::default(), Random::new(7));
        animator.start(temper, 0.0, &mut random);
        let mut now = 0.0;
        while animator.tick(now, &mut random) == Tick::Going {
            assert!(temper == Temper::Wild || (MIN_ANGLE..=MAX_ANGLE).contains(&animator.angle));
            now += 16.0;
            assert!(now < 120_000.0);
        }
        (now, animator)
    }

    #[test]
    fn the_needle_reaches_the_end_after_its_minimum_time() {
        let (ended, animator) = run(Temper::Calm);
        assert!(ended > MIN_ACTIVE_MS && animator.angle >= FINISH_ANGLE);
        assert!(!animator.is_busy() && animator.shake == (0, 0));
    }

    #[test]
    fn a_wild_machine_spins_for_five_seconds_and_goes_back() {
        let (ended, mut animator) = run(Temper::Wild);
        assert!((5000.0..5100.0).contains(&ended));
        animator.reset(ended);
        assert!(animator.angle > -360.0);
        animator.tick(ended + RESET_MS, &mut Random::new(1));
        assert_eq!((animator.angle, animator.motion), (0.0, Motion::Still));
    }
}
