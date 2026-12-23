use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[command("go")]
    fn go(&mut self) {}
}

#[actions] //~ OnlyOneActionsForEachStruct
impl Case {
    #[command("come")]
    fn come(&mut self) {}
}

fn main() {}
