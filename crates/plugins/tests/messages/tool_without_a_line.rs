use plugins::prelude::*;

#[plugin]
struct Counter;

#[actions]
impl Counter {
    #[tool]
    fn count(&mut self) -> u32 { //~ write a line with `///` over the tool
        1
    }
}

fn main() {}
