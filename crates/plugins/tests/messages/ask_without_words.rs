use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("go")]
    #[ask("Where?")] //~ the method has to receive what is written
    fn go(&mut self) {}
}

fn main() {}
