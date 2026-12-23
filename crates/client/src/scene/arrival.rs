pub const DEPTH_STEP: f64 = 37e-12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Arrival(u32);

impl Arrival {
    pub fn behind_earlier(self, depth: f64) -> f64 {
        depth + f64::from(self.0) * DEPTH_STEP
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Present {
    Nobody,
    Others,
}

impl Present {
    pub fn when_empty(is_empty: bool) -> Self {
        if is_empty { Self::Nobody } else { Self::Others }
    }
}

#[derive(Debug, Default)]
pub struct Arrivals(u32);

impl Arrivals {
    pub fn next(&mut self, present: Present) -> Arrival {
        self.0 = match present {
            Present::Nobody => 0,
            Present::Others => self.0.saturating_add(1),
        };
        Arrival(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_came_first_is_nearer_among_equals() {
        let mut arrivals = Arrivals::default();
        let depth = 731.25;
        let [first, second] = [Present::Nobody, Present::Others].map(|present| arrivals.next(present).behind_earlier(depth));
        assert!(first < second && second < depth + 1e-6);
        assert_eq!(arrivals.next(Present::Nobody).behind_earlier(depth), depth);
    }
}
