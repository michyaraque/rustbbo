use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[confirm("Sure?")] //~ goes over a method that has a place
    fn go(&mut self) {}
}

fn main() {}
