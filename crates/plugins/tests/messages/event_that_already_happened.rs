use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
}

#[events]
impl Events for Case {
    fn user_left(&mut self, user: &mut User) { //~ fn(&mut Case, &User)
        user.id = 1;
    }
}

fn main() {}
