use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[menu(Menu::User, "Go")]
    fn go(&mut self, user: User, times: u32) {} //~ write `times: Option<u32>`
}

fn main() {}
