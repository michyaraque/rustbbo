use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("go")]
    fn go(&mut self, name: String, times: u32) {} //~ a `String` takes the rest of the line
}

fn main() {}
