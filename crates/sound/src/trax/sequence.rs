use std::sync::Arc;

use super::data::TraxData;
use super::sample::TraxSampleData;

pub const SAMPLES_PER_SECOND: u32 = 44100;
pub const LEGACY_SAMPLES_PER_BAR: i64 = 88000;
pub const SAMPLES_PER_BAR: f64 = 88200.0;
const ROUND_UP_THRESHOLD_BIAS: f64 = 0.875;

#[derive(Debug, Clone)]
pub struct Note {
    pub start: i64,
    pub sample: Arc<TraxSampleData>,
}

#[derive(Debug, Clone, Default)]
pub struct Sequence {
    pub channels: Vec<Vec<Note>>,
    pub length: i64,
}

pub fn sample_bars(length: usize, cut_mode: bool) -> i64 {
    let bars = length as f64 / SAMPLES_PER_BAR;
    if cut_mode { bars.round() as i64 } else { (bars + ROUND_UP_THRESHOLD_BIAS).floor() as i64 }
}

fn insert(channel: &mut Vec<Note>, start: i64, sample: &Arc<TraxSampleData>) {
    if !channel.iter().any(|n| n.start == start) {
        channel.push(Note { start, sample: sample.clone() });
    }
}

impl Sequence {
    pub fn prepare(data: &TraxData, mut sample: impl FnMut(i32) -> Option<Arc<TraxSampleData>>) -> Option<Self> {
        let cut = data.has_meta_data() && data.meta_cut_mode();
        let mut sequence = Self::default();
        for channel in &data.channels {
            let mut notes = Vec::new();
            let (mut position, mut bars) = (0i64, 0i64);
            let mut cut_pending = false;
            for item in &channel.items {
                let found = sample(item.id)?;
                let step = sample_bars(found.length(), cut);
                if cut {
                    let (mut at_bar, mut at) = (bars, position);
                    let end = bars + item.length as i64;
                    while at_bar < end {
                        if item.id != 0 || cut_pending {
                            insert(&mut notes, at, &found);
                            cut_pending = false;
                        }
                        if step <= 0 {
                            break;
                        }
                        at_bar += step;
                        at = at_bar * LEGACY_SAMPLES_PER_BAR;
                        if at_bar > end {
                            cut_pending = true;
                        }
                    }
                    bars += item.length as i64;
                    position = bars * LEGACY_SAMPLES_PER_BAR;
                } else if step > 0 {
                    for _ in 0..(item.length as i64).div_euclid(step).max(0) {
                        if item.id != 0 {
                            insert(&mut notes, position, &found);
                        }
                        bars += step;
                        position = bars * LEGACY_SAMPLES_PER_BAR;
                    }
                }
                sequence.length = sequence.length.max(position);
            }
            sequence.channels.push(notes);
        }
        Some(sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trax::sample::{Frequency, Scale};

    fn sample(id: i32, bars: f64) -> Arc<TraxSampleData> {
        let left = vec![0.0f32; (bars * SAMPLES_PER_BAR) as usize];
        Arc::new(TraxSampleData::new(id, &left, Frequency::Khz44, Scale::Bit16))
    }

    fn starts(seq: &Sequence, channel: usize) -> Vec<(i64, i32)> {
        seq.channels[channel].iter().map(|n| (n.start, n.sample.id)).collect()
    }

    #[test]
    fn bar_rounding_follows_the_mode() {
        assert_eq!(sample_bars(88200, false), 1);
        assert_eq!(sample_bars(88200 / 8, false), 1);
        assert_eq!(sample_bars(88200 / 8 - 2, false), 0);
        assert_eq!(sample_bars(132300, true), 2);
        assert_eq!(sample_bars(132300, false), 2);
        assert_eq!(sample_bars(100000, true), 1);
    }

    #[test]
    fn legacy_sequence_repeats_samples_and_skips_silence() {
        let samples = [sample(0, 1.0), sample(5, 2.0)];
        let data = TraxData::parse("1:5,4;0,1;5,3");
        let seq = Sequence::prepare(&data, |id| samples.iter().find(|s| s.id == id).cloned()).unwrap();
        assert_eq!(starts(&seq, 0), vec![(0, 5), (2 * LEGACY_SAMPLES_PER_BAR, 5), (5 * LEGACY_SAMPLES_PER_BAR, 5)]);
        assert_eq!(seq.length, 7 * LEGACY_SAMPLES_PER_BAR);
    }

    #[test]
    fn cut_mode_cuts_an_overlong_sample_with_silence() {
        let samples = [sample(0, 1.0), sample(5, 2.0)];
        let data = TraxData::parse("1:5,3;0,2:meta;c,1");
        let seq = Sequence::prepare(&data, |id| samples.iter().find(|s| s.id == id).cloned()).unwrap();
        assert_eq!(starts(&seq, 0), vec![(0, 5), (2 * LEGACY_SAMPLES_PER_BAR, 5), (3 * LEGACY_SAMPLES_PER_BAR, 0)]);
        assert_eq!(seq.length, 5 * LEGACY_SAMPLES_PER_BAR);
    }

    #[test]
    fn a_missing_sample_fails_preparation() {
        let data = TraxData::parse("1:9,1");
        assert!(Sequence::prepare(&data, |_| None).is_none());
    }
}
