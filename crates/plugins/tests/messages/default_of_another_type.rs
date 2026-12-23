use plugins::prelude::*;

#[plugin]
struct Case {
    on: bool,
    #[default("many")] //~ u32
    count: u32,
}

fn main() {}
