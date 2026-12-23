use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[window("Go")]
    fn go(&mut self, ui: &mut Ui, user: User) { //~ a window is only given the `Ui`
        ui.text(user.name);
    }
}

fn main() {}
