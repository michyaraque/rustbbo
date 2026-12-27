use super::Client;
use super::language::file;
use super::world::World;
use crate::api::{Call, Request, WebCall};
use crate::events::{Answer, WebPage, WebReply};
use crate::hosts;
use crate::program::Program;
use crate::requests;

const PLUGIN: &str = "[package.metadata.plugin";
const HOSTS: &str = "hosts";

fn hosts_in(section: &str) -> Option<Vec<String>> {
    let is_alone = |before: &str| !before.ends_with(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '-' | '"'));
    let written = section.match_indices(HOSTS).filter(|(at, _)| is_alone(&section[..*at]));
    let mut values =
        written.filter_map(|(at, _)| section[at + HOSTS.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('['));
    let list = values.next()?.split(']').next()?;
    Some(list.split('"').skip(1).step_by(2).map(str::to_owned).collect())
}

fn declared(manifest: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = manifest.lines().filter(|line| !line.trim_start().starts_with('#')).collect();
    let text = lines.join("\n");
    let mut own = text.split("\n[").map(|section| format!("[{section}")).filter(|section| section.starts_with(PLUGIN)).peekable();
    own.peek()?;
    Some(own.find_map(|section| hosts_in(&section)).unwrap_or_default())
}

fn request_refusal(request: &Request, manifest: &str) -> Option<String> {
    let hosts = declared(manifest)?;
    requests::refusal(request).or_else(|| hosts::refusal(&request.address, &hosts))
}

impl World {
    /// Why the plugin cannot ask for the page of this call, if it asks for one.
    pub fn page_refusal(&self, call: &Call) -> Option<String> {
        let manifest = || std::fs::read_to_string(file("Cargo.toml")).ok();
        match call {
            Call::Web(WebCall::Ask { address } | WebCall::SendJson { address, .. }) => {
                let hosts = declared(&manifest()?)?;
                hosts::refusal(address, &hosts).map(|why| format!("the plugin cannot ask for {address}: {why}"))
            }
            Call::Web(WebCall::Request { request }) => request_refusal(request, &manifest()?)
                .map(|why| format!("the plugin cannot send its request to {}: {why}", request.address)),
            _ => None,
        }
    }
}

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

    /// A request the plugin sent with `Web.request` answers this: `client.page_replies("https://example.com/a", reply)`.
    #[track_caller]
    pub fn page_replies(&mut self, address: &str, reply: WebReply) {
        let mut world = self.world();
        let at = world.replies.iter().position(|(asked, _)| asked == address);
        let waiting: Vec<&str> = world.replies.iter().map(|(asked, _)| asked.as_str()).collect();
        let asked = if waiting.is_empty() { "nothing".to_owned() } else { waiting.join(", ") };
        let tag = at.map(|at| world.replies.remove(at).1);
        drop(world);
        assert!(tag.is_some(), "the plugin has not sent a request to {address}. It waits for {asked}");
        self.happens(WebReply { address: address.to_owned(), tag: tag.unwrap_or_default(), ..reply });
    }

    /// A request the plugin sent answers with a number and a text of JSON: `client.page_replies_json(address, 429, "{}")`.
    #[track_caller]
    pub fn page_replies_json(&mut self, address: &str, status: u16, json: &str) {
        let headers = vec![("content-type".to_owned(), "application/json".to_owned())];
        self.page_replies(address, WebReply { status, body: json.as_bytes().to_vec(), headers, ..WebReply::default() });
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

    #[test]
    fn a_request_goes_only_to_the_hosts_of_the_manifest() {
        let manifest = "[package]\nname = \"x\"\n\n[package.metadata.plugin.permissions]\nweb = { hosts = [\"api.a.com\", \"b.com\"] }\n";
        assert_eq!(request_refusal(&Request::get("https://api.a.com/me"), manifest), None);
        assert_eq!(request_refusal(&Request::post("https://b.com").json(&1), manifest), None);
        let refused = |request: Request, part: &str| {
            let why = request_refusal(&request, manifest);
            assert!(why.as_deref().is_some_and(|why| why.contains(part)), "{why:?}");
        };
        refused(Request::get("https://c.com"), "add \"c.com\"");
        refused(Request::get("https://b.com").text("x"), "sends nothing");
        assert_eq!(request_refusal(&Request::get("https://c.com"), "[package]\nname = \"x\""), None);
    }
}
