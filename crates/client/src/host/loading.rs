const LOADING_START: &str = "Starting";

#[derive(Debug, Clone, Default)]
pub struct Loading {
    pub text: String,
    pub done: usize,
    pub total: usize,
    pub visible: bool,
}

impl Loading {
    pub fn begin(&mut self, total: usize) {
        *self = Self { text: LOADING_START.into(), done: 0, total, visible: true };
    }

    pub fn step(&mut self, text: String) {
        self.done = (self.done + 1).min(self.total);
        self.text = text;
    }

    pub fn finish(&mut self) {
        self.done = self.total;
        self.visible = false;
    }

    pub fn progress(&self) -> f32 {
        (self.done as f32 / self.total.max(1) as f32).min(1.0)
    }
}
