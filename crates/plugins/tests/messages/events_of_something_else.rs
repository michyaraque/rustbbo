use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

struct Other;

#[events]
impl Events for Other { //~ is neither a plugin nor a part of one
    fn arrived(&mut self) {}
}

fn main() {}
