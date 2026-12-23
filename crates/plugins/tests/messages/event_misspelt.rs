use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[events]
impl Events for Case {
    fn wlak(&mut self, step: &mut Walk) { //~ there is no event `wlak`: did you mean `walk`?
        step.cancel();
    }
}

fn main() {}
