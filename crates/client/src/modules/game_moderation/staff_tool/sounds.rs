use crate::modules::game_sound::Cue;

pub const DELAY: f64 = 0.25;
const TUNE: [(Cue, usize); 17] = [
    (Cue::CreditBalance, 9),
    (Cue::DucketBalance, 1),
    (Cue::MessageReceived, 1),
    (Cue::CreditBalance, 4),
    (Cue::DucketBalance, 5),
    (Cue::CreditBalance, 3),
    (Cue::CuckooClock, 4),
    (Cue::MessageReceived, 3),
    (Cue::CreditBalance, 13),
    (Cue::DucketBalance, 1),
    (Cue::MessageReceived, 1),
    (Cue::CreditBalance, 4),
    (Cue::DucketBalance, 5),
    (Cue::CreditBalance, 3),
    (Cue::CuckooClock, 4),
    (Cue::MessageReceived, 3),
    (Cue::CreditBalance, 4),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    Sound(Cue),
    Middle,
    End,
}

#[derive(Debug)]
pub struct Tune {
    started_at: f64,
    cues: Vec<Cue>,
    played: usize,
    halfway: bool,
}

impl Tune {
    pub fn start(now: f64) -> Self {
        let cues = TUNE.iter().flat_map(|&(cue, times)| std::iter::repeat_n(cue, times)).collect();
        Self { started_at: now, cues, played: 0, halfway: false }
    }

    pub fn next(&mut self, now: f64) -> Option<Beat> {
        let beats = (now - self.started_at) / DELAY;
        if !self.halfway && beats >= self.cues.len() as f64 / 2.0 {
            self.halfway = true;
            return Some(Beat::Middle);
        }
        if beats < self.played as f64 {
            return None;
        }
        let beat = self.cues.get(self.played).map_or(Beat::End, |cue| Beat::Sound(*cue));
        self.played += 1;
        Some(beat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tune_plays_every_sound_a_notice_in_the_middle_and_ends() {
        let mut tune = Tune::start(10.0);
        assert_eq!((tune.next(10.0), tune.next(10.1)), (Some(Beat::Sound(Cue::CreditBalance)), None));
        let mut beats = Vec::new();
        while beats.last() != Some(&Beat::End) {
            beats.extend(tune.next(100.0));
        }
        assert_eq!(beats.iter().filter(|beat| matches!(beat, Beat::Sound(_))).count(), 67);
        assert_eq!(beats.iter().filter(|beat| **beat == Beat::Middle).count(), 1);
    }
}
