use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[window("Go", if self.on)] //~ this place has no condition
    fn go(&mut self, ui: &mut Ui) {
        ui.text("x");
    }
}

fn main() {}
