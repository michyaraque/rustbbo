use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[window("Go")]
    fn go(&mut self) {} //~ a view is written as `fn name(&mut self, ui: &mut Ui)`
}

fn main() {}
