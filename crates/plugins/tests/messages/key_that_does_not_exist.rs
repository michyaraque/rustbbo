use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[key(Key::F99)] //~ F99
    fn go(&mut self) {}
}

fn main() {}
