#[derive(Debug)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        (f64::from(low) + self.unit() * f64::from(high - low)).floor() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_between_their_limits() {
        let mut random = Random::new(3);
        assert!((0..500).all(|_| (0.0..1.0).contains(&random.unit())));
        assert!((0..500).all(|_| (200..=400).contains(&random.between(400, 200))));
    }
}
