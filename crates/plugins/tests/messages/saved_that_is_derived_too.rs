use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[saved]
#[derive(Default)] //~ `#[saved]` already gives it this
struct Kept {
    name: String,
}

fn main() {}
