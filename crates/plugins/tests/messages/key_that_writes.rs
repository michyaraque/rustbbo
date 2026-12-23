use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[key(Key::Q)] //~ this key writes in the chat
    fn go(&mut self) {}
}

fn main() {}
