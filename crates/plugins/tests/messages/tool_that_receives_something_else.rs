use plugins::prelude::*;

struct Plan;

#[plugin]
struct Builder;

#[actions]
impl Builder {
    /// Builds it.
    #[tool]
    fn build(&mut self, plan: Plan) { //~ a tool cannot receive a `Plan`
        let _ = plan;
    }
}

fn main() {}
