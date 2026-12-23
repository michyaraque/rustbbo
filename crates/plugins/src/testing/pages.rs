use super::Client;
use super::language::file;
use super::world::World;
use crate::api::{Call, WebCall};
use crate::events::{Answer, WebPage};
use crate::hosts;
use crate::program::Program;

const PLUGIN: &str = "[package.metadata.plugin";
const HOSTS: &str = "hosts";

/// The names between the brackets of `hosts = [ … ]`, wherever it is in some lines.
fn hosts_in(section: &str) -> Option<Vec<String>> {
    let is_alone = |before: &str| !before.ends_with(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '-' | '"'));
    let written = section.match_indices(HOSTS).filter(|(at, _)| is_alone(&section[..*at]));
    let mut values =
        written.filter_map(|(at, _)| section[at + HOSTS.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('['));
    let list = values.next()?.split(']').next()?;
    Some(list.split('"').skip(1).step_by(2).map(str::to_owned).collect())
}

/// The hosts of the permission `web` in the `Cargo.toml` of the plugin, or nothing when it is not the one of a plugin.
fn declared(manifest: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = manifest.lines().filter(|line| !line.trim_start().starts_with('#')).collect();
    let text = lines.join("\n");
    let mut own = text.split("\n[").map(|section| format!("[{section}")).filter(|section| section.starts_with(PLUGIN)).peekable();
    own.peek()?;
    Some(own.find_map(|section| hosts_in(&section)).unwrap_or_default())
}

impl World {
    /// Why the plugin cannot ask for the page of this call, if it asks for one.
    pub fn page_refusal(&self, call: &Call) -> Option<String> {
        let Call::Web(WebCall::Ask { address } | WebCall::SendJson { address, .. }) = call else { return None };
        let hosts = declared(&std::fs::read_to_string(file("Cargo.toml")).ok()?)?;
        hosts::refusal(address, &hosts).map(|why| format!("the plugin cannot ask for {address}: {why}"))
    }
}

/// Answer the pages the plugin asked for with `Web`.
impl<P: Program> Client<P> {
    /// A page the plugin asked for answers this: `client.page_answers("https://example.com/prices", "[1, 2]")`.
    #[track_caller]
    pub fn page_answers(&mut self, address: &str, text: &str) {
        self.answer_page(address, Answer::Fine(text.as_bytes().to_vec()));
    }

    /// A page the plugin asked for says no, with a number: 404 when it does not exist.
    #[track_caller]
    pub fn page_refuses(&mut self, address: &str, number: u16) {
        self.answer_page(address, Answer::Refused(number));
    }

    /// A page the plugin asked for never answers, as when there is no internet.
    #[track_caller]
    pub fn page_fails(&mut self, address: &str) {
        self.answer_page(address, Answer::Failed("there is no internet".to_owned()));
    }

    #[track_caller]
    fn answer_page(&mut self, address: &str, answer: Answer) {
        let mut world = self.world();
        let at = world.pages.iter().position(|asked| asked == address);
        let asked = if world.pages.is_empty() { "nothing".to_owned() } else { world.pages.join(", ") };
        let _ = at.map(|at| world.pages.remove(at));
        drop(world);
        assert!(at.is_some(), "the plugin has not asked for {address}. It waits for {asked}");
        self.happens(WebPage { address: address.to_owned(), answer });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hosts_are_read_from_the_manifest() {
        let manifest = |more: &str| format!("[package]\nname = \"x\"\n\n{PLUGIN}]\nicon = \"a.png\"\n{more}\n\n[lib]\nhosts = [\"no\"]\n");
        let expected = || Some(vec!["a.com".to_owned(), "b.com".to_owned()]);
        for written in [
            "permissions = { chat = true, web = { hosts = [\"a.com\", \"b.com\"] } }",
            "\n[package.metadata.plugin.permissions]\nweb = { en = \"The prices\", hosts = [\n  \"a.com\",\n  \"b.com\",\n] }",
            "\n[package.metadata.plugin.permissions.web]\n# hosts = [\"old.com\"]\nhosts=[\"a.com\",\"b.com\"]",
        ] {
            assert_eq!(declared(&manifest(written)), expected(), "{written}");
        }
        assert_eq!(declared(&manifest("permissions = [\"chat\"]\ndescription = { en = \"Two hosts\" }")), Some(Vec::new()));
        assert_eq!(declared("[package]\nname = \"x\""), None);
    }
}
