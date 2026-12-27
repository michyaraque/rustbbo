use super::Client;
use super::language::file;
use super::world::World;
use crate::api::{Call, Method, WebCall};
use crate::events::{Answer, WebPage, WebReply};
use crate::program::Program;
use crate::requests::{Network, method_named};

const PLUGIN: &str = "[package.metadata.plugin";
const HOSTS: &str = "hosts";
const METHODS: &str = "methods";
const HEADERS: &str = "headers";

fn list_in(section: &str, key: &str) -> Option<Vec<String>> {
    let is_alone = |before: &str| !before.ends_with(|letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '-' | '"'));
    let written = section.match_indices(key).filter(|(at, _)| is_alone(&section[..*at]));
    let mut values = written.filter_map(|(at, _)| section[at + key.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('['));
    let list = values.next()?.split(']').next()?;
    Some(list.split('"').skip(1).step_by(2).map(str::to_owned).collect())
}

fn declared(manifest: &str) -> Option<Network> {
    let lines: Vec<&str> = manifest.lines().filter(|line| !line.trim_start().starts_with('#')).collect();
    let text = lines.join("\n");
    let mut own = text.split("\n[").map(|section| format!("[{section}")).filter(|section| section.starts_with(PLUGIN)).peekable();
    own.peek()?;
    let Some(web) = own.find(|section| list_in(section, HOSTS).is_some()) else { return Some(Network::default()) };
    let list = |key: &str| list_in(&web, key).unwrap_or_default();
    let methods = list(METHODS).iter().filter_map(|name| method_named(name)).collect();
    Some(Network::declared(list(HOSTS), methods, list(HEADERS)))
}

impl World {
    /// Why the plugin cannot ask for the page of this call, if it asks for one.
    pub fn page_refusal(&self, call: &Call) -> Option<String> {
        let network = || declared(&std::fs::read_to_string(file("Cargo.toml")).ok()?);
        let asked = |method: Method, address: &str| {
            network()?.refusal(method, address).map(|why| format!("the plugin cannot ask for {address}: {why}"))
        };
        match call {
            Call::Web(WebCall::Ask { address }) => asked(Method::Get, address),
            Call::Web(WebCall::SendJson { address, .. }) => asked(Method::Post, address),
            Call::Web(WebCall::Request { request }) => {
                network()?.request_refusal(request).map(|why| format!("the plugin cannot send its request to {}: {why}", request.address))
            }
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
    use crate::api::Request;

    fn manifest(more: &str) -> String {
        format!("[package]\nname = \"x\"\n\n{PLUGIN}]\nicon = \"a.png\"\n{more}\n\n[lib]\nhosts = [\"no\"]\n")
    }

    #[test]
    fn the_hosts_are_read_from_the_manifest() {
        let expected = || Some(vec!["a.com".to_owned(), "b.com".to_owned()]);
        for written in [
            "permissions = { chat = true, web = { hosts = [\"a.com\", \"b.com\"] } }",
            "\n[package.metadata.plugin.permissions]\nweb = { en = \"The prices\", hosts = [\n  \"a.com\",\n  \"b.com\",\n] }",
            "\n[package.metadata.plugin.permissions.web]\n# hosts = [\"old.com\"]\nhosts=[\"a.com\",\"b.com\"]",
        ] {
            assert_eq!(declared(&manifest(written)).map(|network| network.hosts), expected(), "{written}");
        }
        assert_eq!(declared(&manifest("permissions = [\"chat\"]\ndescription = { en = \"Two hosts\" }")), Some(Network::default()));
        assert_eq!(declared("[package]\nname = \"x\""), None);
    }

    #[test]
    fn the_methods_and_headers_are_read_with_the_hosts() {
        let section = "\n[package.metadata.plugin.permissions.web]\nhosts = [\"a.com\"]\nmethods = [\"GET\", \"DELETE\", \"get\"]\n\
                       headers = [\"Authorization\"]\ndoes = { en = \"It reads the headers = [\\\"x\\\"] of a.com\" }";
        let network = declared(&manifest(section)).expect("a plugin");
        assert_eq!((network.methods, network.headers), (vec![Method::Get, Method::Delete], vec!["Authorization".to_owned()]));
        let plain = declared(&manifest("permissions = { web = { hosts = [\"a.com\"] } }")).expect("a plugin");
        assert_eq!((plain.methods.as_slice(), plain.headers.len()), (crate::requests::PLAIN_METHODS.as_slice(), 0));
    }

    #[test]
    fn a_request_goes_only_to_the_hosts_of_the_manifest_and_only_as_it_says() {
        let written = "\n[package.metadata.plugin.permissions]\nweb = { hosts = [\"api.a.com\", \"b.com\"] }\n";
        let network = declared(&manifest(written)).expect("a plugin");
        assert_eq!(network.request_refusal(&Request::get("https://api.a.com/me")), None);
        assert_eq!(network.request_refusal(&Request::post("https://b.com").json(&1)), None);
        let refused = |request: Request, part: &str| {
            let why = network.request_refusal(&request);
            assert!(why.as_deref().is_some_and(|why| why.contains(part)), "{why:?}");
        };
        refused(Request::get("https://c.com"), "add \"c.com\"");
        refused(Request::get("https://b.com").text("x"), "sends nothing");
        refused(Request::delete("https://b.com/1"), "methods = [\"GET\", \"POST\", \"DELETE\"]");
        refused(Request::get("https://b.com").header("Authorization", "Bot x"), "add \"Authorization\" to the headers");
    }
}
