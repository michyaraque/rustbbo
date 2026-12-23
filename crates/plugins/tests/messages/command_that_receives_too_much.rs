use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("go")]
    fn go(&mut self, look: Look) {} //~ the method of an action cannot receive a `plugins::looks::Look`
}

fn main() {}
