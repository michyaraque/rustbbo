use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
    #[default(std::time::Instant::now())]
    since: std::time::Instant, //~ `Instant` cannot be saved
}

fn main() {}
