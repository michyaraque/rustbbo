const HIGHEST_SEMITONE: i32 = 12;
const LOWEST_SEMITONE: i32 = -12;
const SEMITONES: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pitch {
    ByHeight,
    Fixed,
}

pub fn pitch_at(height: f64, pitch: Pitch) -> f64 {
    let mut semitone = (height * 2.0) as i32;
    if semitone > HIGHEST_SEMITONE {
        semitone = 0.min(LOWEST_SEMITONE + (semitone - HIGHEST_SEMITONE - 1));
    }
    match pitch {
        Pitch::Fixed => 1.0,
        Pitch::ByHeight => 2f64.powf(f64::from(semitone) / SEMITONES),
    }
}
