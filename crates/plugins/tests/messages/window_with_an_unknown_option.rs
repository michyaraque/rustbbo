use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[window("Go", with = 300)] //~ it takes `width`, `height`, `resizable`
    fn go(&mut self, ui: &mut Ui) {
        ui.text("x");
    }
}

fn main() {}
