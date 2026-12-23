use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[key("F6")] //~ write the key as `Key::F6`
    fn go(&mut self) {}
}

fn main() {}
