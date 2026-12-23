use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[events]
impl Events for Case {
    fn walk(&mut self, step: &mut Line) { //~ expected `plugins::events::Walk`
        step.cancel();
    }
}

fn main() {}
