use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[overlay]
    #[command("go")]
    fn go(&mut self, over: &mut Overlay) { //~ an overlay is written alone
        over.tile(1, 1).text("x");
    }
}

fn main() {}
