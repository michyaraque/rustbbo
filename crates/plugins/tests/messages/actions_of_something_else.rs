use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

struct Other;

#[actions]
impl Other { //~ is neither a plugin nor a part of one
    #[command("go")]
    fn go(&mut self) {}
}

fn main() {}
