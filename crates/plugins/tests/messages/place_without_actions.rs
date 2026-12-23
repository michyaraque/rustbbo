use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

impl Case {
    #[command("go")] //~ goes over a method of an `impl` that has `#[actions]`
    fn go(&mut self) {}
}

fn main() {}
