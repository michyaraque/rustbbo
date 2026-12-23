use plugins::prelude::*;

#[derive(Clone, Copy, PartialEq, Choice)]
enum Mood {
    Calm,
    Loud(u8), //~ each choice is only a name
}

fn main() {}
