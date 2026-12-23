use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("Go Now")] //~ a command is one lower case word
    fn go(&mut self) {}
}

fn main() {}
