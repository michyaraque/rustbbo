use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[comand("go")] //~ there is no `#[comand]`: did you mean `#[command]`?
    fn go(&mut self) {}
}

fn main() {}
