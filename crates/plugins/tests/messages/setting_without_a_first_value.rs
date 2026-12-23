use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
    day: Weekday, //~ write it like `#[default(…)]`
}

fn main() {}
