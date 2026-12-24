use avatar::compose::{EffectPose, Pose};

use super::render::{FRAME_MS, frame_counter};

#[derive(Debug, Clone, Copy, Default)]
pub struct Cadence {
    moves: Option<Pose>,
    count: u32,
    since_ms: f64,
    effect: Option<EffectPose>,
}

fn moves_of(pose: Pose) -> Pose {
    Pose { body: 0, counter: 0, since: 0, effect: pose.effect.map(|effect| EffectPose { start: 0, ..effect }), ..pose }
}

fn frames(ms: f64) -> u32 {
    (ms / FRAME_MS) as u32
}

impl Cadence {
    pub fn keep(&mut self, mut pose: Pose, effect_since_ms: f64, now_ms: f64) -> Pose {
        let moves = moves_of(pose);
        if self.moves != Some(moves) {
            let count = if self.moves.is_some() { self.at(now_ms) + 1 } else { frame_counter(now_ms) };
            (self.moves, self.count, self.since_ms) = (Some(moves), count, now_ms);
        }
        pose.counter = self.at(now_ms);
        if self.effect.map(|effect| effect.id) != pose.effect.map(|effect| effect.id) {
            let start = pose.counter.saturating_sub(frames(now_ms - effect_since_ms) + 1);
            self.effect = pose.effect.map(|effect| EffectPose { start, ..effect });
        }
        pose.effect = self.effect;
        pose
    }

    fn at(&self, now_ms: f64) -> u32 {
        self.count + frames(now_ms - self.since_ms)
    }
}

#[cfg(test)]
mod tests {
    use avatar::compose::Posture;

    use super::*;

    #[test]
    fn what_changes_shows_its_next_picture_at_once_and_for_its_whole_time() {
        let (mut cadence, still) = (Cadence::default(), Pose::default());
        let walking = Pose { posture: Posture::Walk, ..still };
        let mut count = |pose: Pose, now: f64| cadence.keep(pose, 0.0, now).counter;
        assert_eq!((count(still, 8200.0), count(still, 8250.0)), (100, 100));
        assert_eq!((count(walking, 8260.0), count(walking, 8341.0), count(walking, 8342.0)), (101, 101, 102));
        assert_eq!(count(Pose { body: 3, ..walking }, 8350.0), 102, "the body turns without a new picture");
        assert_eq!(count(Pose { head: 3, ..walking }, 8360.0), 103);
    }

    #[test]
    fn an_effect_goes_on_from_when_it_was_put_on() {
        let (mut cadence, id) = (Cadence::default(), 5);
        let worn = Pose { effect: Some(EffectPose { id, start: 0 }), ..Pose::default() };
        let first = cadence.keep(worn, 8200.0 - 4.0 * FRAME_MS, 8200.0);
        assert_eq!((first.counter, first.effect), (100, Some(EffectPose { id, start: 95 })));
        let turned = cadence.keep(Pose { head: 2, ..worn }, 0.0, 8210.0);
        assert_eq!((turned.counter, turned.effect), (101, first.effect));
        assert_eq!(cadence.keep(Pose::default(), 0.0, 8220.0).effect, None);
    }
}
