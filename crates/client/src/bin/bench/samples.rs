#[derive(Debug, Clone, Default)]
pub struct Samples(Vec<f32>);

impl Samples {
    pub fn push(&mut self, value: f32) {
        self.0.push(value);
    }

    pub fn sort(&mut self) {
        self.0.sort_unstable_by(f32::total_cmp);
    }

    fn at(&self, part: usize, whole: usize) -> f32 {
        let last = self.0.len().saturating_sub(1);
        self.0.get(last * part / whole).copied().unwrap_or_default()
    }

    pub fn median(&self) -> f32 {
        self.at(1, 2)
    }

    pub fn p99(&self) -> f32 {
        self.at(99, 100)
    }

    pub fn mean(&self) -> f32 {
        self.0.iter().sum::<f32>() / self.0.len().max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_read_the_sorted_values() {
        let mut samples = Samples::default();
        (1..=101).rev().for_each(|v| samples.push(v as f32));
        samples.sort();
        assert_eq!((samples.median(), samples.p99(), samples.mean()), (51.0, 100.0, 51.0));
        assert_eq!(Samples::default().median(), 0.0);
    }
}
