use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[events]
impl Events for Case {
    fn walk(&mut self, step: &mut Walk, times: u32) { //~ has 3 parameters
    }
}

fn main() {}
