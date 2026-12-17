pub const SAMPLE_VALUE_MULTIPLIER: f64 = 1.0 / 32768.0;
const MASK_8BIT: i32 = 255;
const MASK_16BIT: i32 = 65535;
const OFFSET_8BIT: i32 = 127;
const OFFSET_16BIT: i32 = 32767;
const FADEOUT_LENGTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    Khz44,
    Khz22,
    Khz11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Bit16,
    Bit8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraxSampleData {
    pub id: i32,
    data: Vec<i32>,
    samples_per_value: usize,
    sample_repeats: usize,
}

impl TraxSampleData {
    pub fn new(id: i32, left: &[f32], frequency: Frequency, scale: Scale) -> Self {
        let sample_repeats = match frequency {
            Frequency::Khz22 => 2,
            Frequency::Khz11 => 4,
            Frequency::Khz44 => 1,
        };
        let (samples_per_value, range) = match scale {
            Scale::Bit8 => (4, 256i64),
            Scale::Bit16 => (2, 65536i64),
        };
        let per = samples_per_value * sample_repeats;
        let frames = left.len() / per * per;
        let mut data = vec![0i32; frames / per];
        let step = 1.0 / (range as f64 / 2.0);
        let count = frames / sample_repeats;
        let mut packed: i32 = 0;
        let mut read = left.iter().take(frames).map(|&v| v as f64);
        for b in 0..count {
            let mut value = read.next().unwrap_or(0.0);
            for p in 2..=sample_repeats {
                let next = read.next().unwrap_or(0.0);
                let v = p as f64;
                value = (value * (v - 1.0)) / v + next / v;
            }
            if b + 1 + FADEOUT_LENGTH >= count {
                value *= (count - b - 1) as f64 / FADEOUT_LENGTH as f64;
            }
            let level = (((value + 1.0) / step).trunc() as i64).clamp(0, range - 1);
            packed = (packed as i64).wrapping_mul(range).wrapping_add(level) as i32;
            if b % samples_per_value == samples_per_value - 1 {
                data[b / samples_per_value] = packed;
                packed = 0;
            }
        }
        Self { id, data, samples_per_value, sample_repeats }
    }

    pub fn length(&self) -> usize {
        self.data.len() * self.samples_per_value * self.sample_repeats
    }

    pub fn heap_bytes(&self) -> usize {
        self.data.capacity() * std::mem::size_of::<i32>()
    }

    fn values(&self, value: i32, mut each: impl FnMut(i32)) {
        if self.samples_per_value == 2 {
            each(((value >> 16) & MASK_16BIT) - OFFSET_16BIT);
            each((value & MASK_16BIT) - OFFSET_16BIT);
        } else {
            each((((value >> 24) & MASK_8BIT) - OFFSET_8BIT) << 8);
            each((((value >> 16) & MASK_8BIT) - OFFSET_8BIT) << 8);
            each((((value >> 8) & MASK_8BIT) - OFFSET_8BIT) << 8);
            each(((value & MASK_8BIT) - OFFSET_8BIT) << 8);
        }
    }

    pub fn set_sample(&self, buffer: &mut [i32], offset: i64, count: i64, position: i64) -> i64 {
        self.write(buffer, offset, count, position, true)
    }

    pub fn add_sample(&self, buffer: &mut [i32], offset: i64, count: i64, position: i64) -> i64 {
        self.write(buffer, offset, count, position, false)
    }

    fn write(&self, buffer: &mut [i32], mut offset: i64, mut count: i64, position: i64, set: bool) -> i64 {
        let per = (self.samples_per_value * self.sample_repeats) as i64;
        let mut index = position.div_euclid(per);
        if offset < 0 {
            count += offset;
            offset = 0;
        }
        let len = buffer.len() as i64;
        if count > len - offset {
            count = len - offset;
        }
        let mut values = count.div_euclid(per);
        let available = self.data.len() as i64 - index;
        let mut zeros = 0;
        if values > available {
            if set {
                zeros = ((values - available) * per).min(len - offset);
            }
            values = available;
        }
        let mut t = offset as usize;
        while values > 0 {
            values -= 1;
            let value = self.data.get(index as usize).copied().unwrap_or(0);
            index += 1;
            self.values(value, |v| {
                for _ in 0..self.sample_repeats {
                    if let Some(slot) = buffer.get_mut(t) {
                        if set {
                            *slot = v;
                        } else {
                            *slot += v;
                        }
                    }
                    t += 1;
                }
            });
        }
        while zeros > 0 {
            zeros -= 1;
            if let Some(slot) = buffer.get_mut(t) {
                *slot = 0;
            }
            t += 1;
        }
        index * per
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_bit_packing_round_trips_levels() {
        let left: Vec<f32> = (0..100).map(|i| if i < 50 { 0.5 } else { -0.25 }).collect();
        let sample = TraxSampleData::new(3, &left, Frequency::Khz44, Scale::Bit16);
        assert_eq!(sample.length(), 100);
        let mut buffer = vec![0i32; 100];
        let next = sample.set_sample(&mut buffer, 0, 100, 0);
        assert_eq!(next, 100);
        assert_eq!(buffer[0], 16384 + 32768 - OFFSET_16BIT);
        assert_eq!(buffer[60], 24576 - OFFSET_16BIT);
        assert_eq!(buffer[99], 32768 - OFFSET_16BIT);
    }

    #[test]
    fn tail_fades_out_over_the_last_samples() {
        let left = vec![1.0f32; 64];
        let sample = TraxSampleData::new(1, &left, Frequency::Khz44, Scale::Bit16);
        let mut buffer = vec![0i32; 64];
        sample.set_sample(&mut buffer, 0, 64, 0);
        assert_eq!(buffer[0], 65535 - OFFSET_16BIT);
        assert_eq!(buffer[63], 32768 - OFFSET_16BIT);
        assert!(buffer[40] < buffer[30]);
    }

    #[test]
    fn set_pads_with_silence_past_the_end_and_add_mixes() {
        let left = vec![0.0f32; 4];
        let sample = TraxSampleData::new(2, &left, Frequency::Khz44, Scale::Bit16);
        let mut buffer = vec![7i32; 10];
        let next = sample.set_sample(&mut buffer, 2, 8, 0);
        assert_eq!(next, 4);
        assert_eq!(&buffer[..2], &[7, 7]);
        assert_eq!(buffer[6..], [0, 0, 0, 0]);
        let mut mixed = vec![10i32; 4];
        sample.add_sample(&mut mixed, 0, 4, 0);
        assert_eq!(mixed[0], 10 + 32768 - OFFSET_16BIT);
    }
}
