use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[key(Key::F6)]
    fn go(&mut self, times: u32) {} //~ `#[key]` gives nothing to the method
}

fn main() {}
