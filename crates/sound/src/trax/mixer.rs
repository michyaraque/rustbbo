use super::sample::SAMPLE_VALUE_MULTIPLIER;
use super::sequence::Sequence;

pub const BUFFER_LENGTH: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: i64,
    pub end: i64,
    pub fade_in: i64,
    pub fade_out: i64,
}

pub struct TraxMixer {
    sequence: Sequence,
    range: Range,
    position: i64,
    mixing: Vec<i32>,
}

impl TraxMixer {
    pub fn new(sequence: Sequence, range: Range) -> Self {
        Self { sequence, position: range.start, range, mixing: vec![0; BUFFER_LENGTH] }
    }

    pub fn frames(&self) -> i64 {
        (self.range.end - self.range.start).max(0)
    }

    pub fn read(&mut self, out: &mut [f32], clamp: bool) -> usize {
        let count = (BUFFER_LENGTH as i64).min(self.range.end - self.position);
        if count <= 0 {
            return 0;
        }
        self.mix_next_block();
        let span = self.range.end - self.range.start;
        for s in 0..count as usize {
            let at = self.position - self.range.start + s as i64;
            let mut value = self.mixing[s] as f64 * SAMPLE_VALUE_MULTIPLIER;
            if self.range.fade_in > 0 && at < self.range.fade_in {
                value *= at as f64 / self.range.fade_in as f64;
            }
            if self.range.fade_out > 0 && span - at <= self.range.fade_out {
                value *= ((span - at) as f64 / self.range.fade_out as f64).max(0.0);
            }
            if let Some(slot) = out.get_mut(s) {
                *slot = if clamp { value.clamp(-1.0, 1.0) as f32 } else { value as f32 };
            }
        }
        self.position += BUFFER_LENGTH as i64;
        count as usize
    }

    fn mix_next_block(&mut self) {
        let channels = self.sequence.channels.len();
        let position = self.position;
        for t in (0..channels).rev() {
            let notes = &self.sequence.channels[t];
            let mut a: i64 = 0;
            while (a as usize) < notes.len() && notes[a as usize].start < position {
                a += 1;
            }
            a -= 1;
            let note = |i: i64| if i >= 0 { notes.get(i as usize) } else { None };
            let mut sample = note(a).map(|n| &n.sample);
            let mut offset = 0i64;
            if let Some(n) = note(a) {
                offset = position - n.start;
                if n.sample.id == 0 || offset < 0 {
                    sample = None;
                }
            }
            let mut d = BUFFER_LENGTH as i64;
            if self.sequence.length - position < d {
                d = self.sequence.length - position;
            }
            let mut c = 0i64;
            while c < d {
                let mut f = d;
                if a < notes.len() as i64 - 1 {
                    let next = note(a + 1).map_or(0, |n| n.start);
                    if d + position >= next {
                        f = next - position;
                    }
                }
                if f > d - c {
                    f = d - c;
                }
                if t == channels - 1 {
                    match sample {
                        Some(s) => {
                            offset = s.set_sample(&mut self.mixing, c, f, offset);
                            c += f;
                        }
                        None => {
                            for _ in 0..f.max(0) {
                                if let Some(slot) = self.mixing.get_mut(c as usize) {
                                    *slot = 0;
                                }
                                c += 1;
                            }
                        }
                    }
                } else {
                    if let Some(s) = sample {
                        offset = s.add_sample(&mut self.mixing, c, f, offset);
                    }
                    c += f;
                }
                if c < d {
                    a += 1;
                    sample = note(a).map(|n| &n.sample).filter(|s| s.id != 0);
                    offset = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::trax::sample::{Frequency, Scale, TraxSampleData};
    use crate::trax::sequence::Note;

    fn constant(id: i32, value: f32, len: usize) -> Arc<TraxSampleData> {
        Arc::new(TraxSampleData::new(id, &vec![value; len], Frequency::Khz44, Scale::Bit16))
    }

    fn render(mixer: &mut TraxMixer) -> Vec<f32> {
        let mut out = Vec::new();
        let mut block = vec![0f32; BUFFER_LENGTH];
        loop {
            let n = mixer.read(&mut block, true);
            if n == 0 {
                return out;
            }
            out.extend_from_slice(&block[..n]);
        }
    }

    #[test]
    fn channels_are_summed_and_scaled() {
        let a = constant(1, 0.25, 20000);
        let b = constant(2, 0.125, 20000);
        let sequence = Sequence { channels: vec![vec![Note { start: 0, sample: a }], vec![Note { start: 0, sample: b }]], length: 20000 };
        let mut mixer = TraxMixer::new(sequence, Range { start: 0, end: 20000, fade_in: 0, fade_out: 0 });
        let out = render(&mut mixer);
        assert_eq!(out.len(), 20000);
        let expected = ((8192 + 32768 - 32767) + (4096 + 32768 - 32767)) as f64 / 32768.0;
        assert!((out[100] as f64 - expected).abs() < 1e-6);
    }

    #[test]
    fn silence_sample_and_gaps_render_zero() {
        let tone = constant(4, 0.5, 4000);
        let silence = constant(0, 0.5, 4000);
        let sequence =
            Sequence { channels: vec![vec![Note { start: 0, sample: tone }, Note { start: 10000, sample: silence }]], length: 16000 };
        let mut mixer = TraxMixer::new(sequence, Range { start: 0, end: 16000, fade_in: 0, fade_out: 0 });
        let out = render(&mut mixer);
        assert!(out[10] > 0.4);
        assert_eq!(out[5000], 0.0);
        assert_eq!(out[12000], 0.0);
    }

    #[test]
    fn fades_scale_the_start_and_end() {
        let tone = constant(4, 0.5, 30000);
        let sequence = Sequence { channels: vec![vec![Note { start: 0, sample: tone }]], length: 20000 };
        let mut mixer = TraxMixer::new(sequence, Range { start: 0, end: 20000, fade_in: 1000, fade_out: 1000 });
        let out = render(&mut mixer);
        assert_eq!(out[0], 0.0);
        assert!((out[500] - out[5000] / 2.0).abs() < 1e-4);
        assert!(out[19999] < out[19000]);
    }

    #[test]
    fn starting_mid_song_offsets_into_the_playing_sample() {
        let tone = constant(4, 0.5, 30000);
        let sequence = Sequence { channels: vec![vec![Note { start: 0, sample: tone }]], length: 30000 };
        let mut mixer = TraxMixer::new(sequence, Range { start: 10000, end: 30000, fade_in: 0, fade_out: 0 });
        assert_eq!(mixer.frames(), 20000);
        let out = render(&mut mixer);
        assert_eq!(out.len(), 20000);
        assert!(out[0] > 0.4);
    }
}
