use super::list::KNOWN;

const PREFIX: char = ':';

/// A command that somebody else than the client answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub name: String,
    pub description: String,
    pub owner: String,
}

/// What Tab can turn the text into.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Options {
    pub text: String,
    pub choices: Vec<String>,
}

/// The names behind a colon that start like the text.
pub fn commands_like(text: &str, added: &[Added]) -> Vec<String> {
    let Some(start) = text.strip_prefix(PREFIX).filter(|start| !start.contains(' ')) else { return Vec::new() };
    let start = start.to_lowercase();
    let known = KNOWN.iter().map(|command| command.name).chain(added.iter().map(|command| command.name.as_str()));
    let mut found: Vec<String> = known.filter(|name| name.starts_with(&start)).map(|name| format!("{PREFIX}{name}")).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Goes through the choices, one with each press of Tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Completer {
    options: Options,
    at: usize,
}

impl Completer {
    pub fn is_showing(&self, text: &str) -> bool {
        self.options.choices.get(self.at).is_some_and(|shown| shown == text)
    }

    pub fn start(&mut self, options: Options) -> Option<&str> {
        self.at = options.choices.iter().position(|choice| *choice == options.text).map_or(0, |at| at + 1) % options.choices.len().max(1);
        self.options = options;
        self.options.choices.get(self.at).map(String::as_str)
    }

    pub fn step(&mut self, backward: bool) -> Option<&str> {
        let count = self.options.choices.len();
        self.at = (self.at + if backward { count - 1 } else { 1 }) % count.max(1);
        self.options.choices.get(self.at).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commands_of_the_client_and_the_added_ones_are_found_together() {
        let added = [Added { name: "flight".into(), description: String::new(), owner: "birds".into() }];
        assert_eq!(commands_like(":FL", &added), [":flight", ":flip", ":floor"]);
        assert!(commands_like("fl", &added).is_empty() && commands_like(":kick P", &added).is_empty());
        assert_eq!(commands_like(":", &added).len(), KNOWN.len() + 1);
    }

    #[test]
    fn tab_goes_through_them_and_starts_again() {
        let options = |text: &str| Options { text: text.into(), choices: vec![":flip".into(), ":floor".into()] };
        let mut completer = Completer::default();
        assert_eq!(completer.start(options(":fl")), Some(":flip"));
        assert!(completer.is_showing(":flip") && !completer.is_showing(":fl"));
        assert_eq!(completer.step(false), Some(":floor"));
        assert_eq!(completer.step(false), Some(":flip"));
        assert_eq!(completer.step(true), Some(":floor"));
        assert_eq!(completer.start(options(":flip")), Some(":floor"));
        assert_eq!(completer.start(Options::default()), None);
    }
}
