use platform::clock::Instant;

pub struct Laps(Instant);

impl Laps {
    pub fn start() -> Self {
        Self(Instant::now())
    }

    pub fn lap(&mut self, step: &str) {
        let now = Instant::now();
        log::debug!("{step} took {:.1} ms", (now - self.0).as_secs_f64() * 1000.0);
        self.0 = now;
    }
}
