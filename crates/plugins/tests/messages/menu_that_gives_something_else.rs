use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[actions]
impl Case {
    #[menu(Menu::User, "Go")]
    fn go(&mut self, bot: Bot) {} //~ `Menu::User` gives a `User`: receive it as `user: User`
}

fn main() {}
