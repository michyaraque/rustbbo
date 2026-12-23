use plugins::prelude::*;

#[part]
struct Lamp {
    #[skip]
    timer: Timer,
}

impl Lamp {
    fn wait(&mut self) {
        self.timer.after(Duration::from_secs(1), |lamp| lamp.shine()); //~ type
    }

    fn shine(&mut self) {}
}

#[plugin]
struct House {
    #[part]
    lamp: Lamp,
}

fn main() {}
