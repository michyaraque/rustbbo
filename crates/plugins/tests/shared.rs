use plugins::prelude::*;
use plugins::program::Part;
use plugins::testing::Client;

#[plugin]
struct Sharer;

#[actions]
impl Sharer {
    /// Answers the number plus one.
    #[tool(shared)]
    fn plus(&mut self, value: u32) -> u32 {
        value + 1
    }

    /// A private tool.
    #[tool]
    fn secret(&mut self) -> &'static str {
        "secret"
    }
}

#[test]
fn shared_tools_are_kept_apart_from_private_tools() {
    let client = Client::with(Sharer);
    let shared = Part::shared_tools(client.plugin());
    let own = Part::tools(client.plugin());
    assert_eq!(shared.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), ["plus"]);
    assert_eq!(own.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), ["plus", "secret"]);
}
