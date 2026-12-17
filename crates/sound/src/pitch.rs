const SILENT_START_MS: f64 = 50.0;
const FADE_IN_END_MS: f64 = 175.0;

pub fn pitched(samples: &[f32], pitch: f64) -> Vec<f32> {
    let count = ((samples.len() as f64 * pitch).floor().max(0.0)) as usize;
    let mut out = Vec::with_capacity(count);
    let mut at = 0.0f64;
    for _ in 0..count {
        let index = at.floor() as usize;
        let Some(&value) = samples.get(index) else { break };
        out.push(value.clamp(-1.0, 1.0));
        at += pitch;
    }
    out
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Envelope {
    elapsed: f64,
    started: f64,
    full: bool,
}

impl Envelope {
    pub fn restart(&mut self) {
        self.started = self.elapsed;
        self.full = false;
    }

    pub fn update(&mut self, dt_ms: f64, volume: f32) -> Option<f32> {
        self.elapsed += dt_ms;
        let t = self.elapsed - self.started;
        if self.started > 0.0 && t < SILENT_START_MS {
            Some(0.0)
        } else if self.started > 0.0 && t < FADE_IN_END_MS {
            Some(volume * (t / FADE_IN_END_MS) as f32)
        } else if !self.full {
            self.full = true;
            Some(volume)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_steps_through_the_source_by_nearest_index() {
        let src = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7];
        assert_eq!(pitched(&src, 2.0), vec![0.0, 0.2, 0.4, 0.6]);
        assert_eq!(pitched(&src, 0.5), vec![0.0, 0.0, 0.1, 0.1]);
        assert_eq!(pitched(&src, 1.0), src.to_vec());
    }

    #[test]
    fn envelope_stays_silent_then_ramps_in() {
        let mut env = Envelope::default();
        assert_eq!(env.update(16.0, 0.8), Some(0.8));
        assert_eq!(env.update(16.0, 0.8), None);
        env.restart();
        assert_eq!(env.update(40.0, 0.8), Some(0.0));
        let ramp = env.update(60.0, 0.8).unwrap();
        assert!((ramp - 0.8 * 100.0 / 175.0).abs() < 1e-6);
        assert_eq!(env.update(100.0, 0.8), Some(0.8));
        assert_eq!(env.update(16.0, 0.8), None);
    }
}
