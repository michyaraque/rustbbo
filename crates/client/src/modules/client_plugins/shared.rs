use plugins::api::Talk;
use plugins::tools::ToolSpec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedTool {
    pub owner: String,
    pub owner_name: String,
    pub exposed: String,
    pub tool: ToolSpec,
}

impl SharedTool {
    pub fn of(owner: &str, owner_name: &str, tool: &ToolSpec) -> Self {
        Self { owner: owner.to_owned(), owner_name: owner_name.to_owned(), exposed: exposed_name(owner, &tool.name), tool: tool.clone() }
    }

    pub fn spec(&self) -> ToolSpec {
        ToolSpec { name: self.exposed.clone(), help: format!("{}: {}", self.owner_name, self.tool.help), schema: self.tool.schema.clone() }
    }
}

pub fn exposed_name(owner: &str, tool: &str) -> String {
    format!("{}__{}", owner.replace('-', "_"), tool)
}

pub fn owners(tools: &[SharedTool], plugin: &str) -> Vec<String> {
    let mut owners = Vec::new();
    for tool in tools.iter().filter(|tool| tool.owner != plugin) {
        if !owners.contains(&tool.owner) {
            owners.push(tool.owner.clone());
        }
    }
    owners
}

pub fn attach(talk: &mut Talk, plugin: &str, tools: &[SharedTool], allows: impl Fn(&str) -> bool) {
    for tool in tools.iter().filter(|tool| tool.owner != plugin && allows(&tool.owner)) {
        if !talk.tools.iter().any(|known| known.name == tool.exposed) {
            talk.tools.push(tool.spec());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> ToolSpec {
        ToolSpec { name: name.to_owned(), help: "Does it".to_owned(), schema: "{}".to_owned() }
    }

    #[test]
    fn a_shared_tool_is_named_after_its_owner_and_only_attached_when_allowed() {
        let tools = [SharedTool::of("easy-build", "Ezbuilder", &tool("build"))];
        let mut talk = Talk::new("You build.").say("go");
        attach(&mut talk, "agent", &tools, |_| false);
        assert!(talk.tools.is_empty());
        attach(&mut talk, "agent", &tools, |owner| owner == "easy-build");
        assert_eq!(talk.tools.len(), 1);
        assert_eq!(talk.tools[0].name, "easy_build__build");
        assert!(talk.tools[0].help.starts_with("Ezbuilder: "));
        assert_eq!(owners(&tools, "easy-build"), Vec::<String>::new());
        assert_eq!(owners(&tools, "agent"), ["easy-build"]);
    }
}
