use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[window(width = 300)] //~ #[window("Title", width = 320)]
    fn go(&mut self, ui: &mut Ui) {
        ui.text("x");
    }
}

fn main() {}
