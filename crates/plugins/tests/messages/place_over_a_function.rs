use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("go")]
    fn go() {} //~ write `fn go(&mut self)`
}

fn main() {}
