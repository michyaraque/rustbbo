use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[menu(Menu::User)] //~ #[menu(Menu::User, "What it does")]
    fn go(&mut self, user: User) {
        user.respect();
    }
}

fn main() {}
