use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

struct Odd;

#[saved]
struct Kept {
    sound: Sound, //~ does not know the first value
}

fn main() {}
