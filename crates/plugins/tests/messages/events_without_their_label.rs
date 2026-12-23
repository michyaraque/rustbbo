use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

impl Events for Case { //~ `#[events]` is missing over this `impl`
    fn arrived(&mut self, _: &Arrived) {}
}

fn main() {}
