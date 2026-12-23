use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[toolbar("icno.png", "Go")] //~ did you mean "icon.png"?
    fn go(&mut self) {}
}

fn main() {}
