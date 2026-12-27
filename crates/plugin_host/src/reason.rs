use plugins::api::Method;
use plugins::permission::Permission;
use plugins::requests::{self, Network, method_name};
use serde::{Deserialize, Serialize};

use crate::about::{About, AboutError, Shape, Texts, check_count, check_texts, is_host, told};

const LONGEST_WHY: usize = 120;
const LONGEST_DOES: usize = 300;
const MOST_HOSTS: usize = 20;
const MOST_PERMISSIONS: usize = 100;
const LONGEST_NAME: usize = 40;
const DOTS: [char; 5] = ['.', '．', '。', '｡', '․'];
const DOES: &str = "line of what it does";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    #[serde(default, skip_serializing_if = "Texts::is_empty")]
    pub why: Texts,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
    #[serde(default, skip_serializing_if = "Texts::is_empty")]
    pub does: Texts,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<Method>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<String>,
}

fn is_like_a_page(piece: &str) -> bool {
    let mut parts = piece.trim_matches(DOTS).rsplit(DOTS);
    let ends_like_one = parts.next().is_some_and(|last| last.chars().count() > 1 && last.chars().all(char::is_alphabetic));
    ends_like_one && parts.next().is_some_and(|before| !before.is_empty())
}

fn link_in(text: &str) -> Option<&str> {
    let is_apart = |letter: char| !letter.is_alphanumeric() && letter != '-' && !DOTS.contains(&letter);
    text.split_whitespace().find(|word| word.contains("://") || word.split(is_apart).any(is_like_a_page))
}

fn twice<T: PartialEq>(items: &[T]) -> Option<&T> {
    items.iter().enumerate().find(|(at, item)| items[..*at].contains(item)).map(|(_, item)| item)
}

impl Reason {
    pub fn check(&self, name: &str) -> Result<(), AboutError> {
        check_texts("reason", &self.why, LONGEST_WHY, Shape::Line)?;
        check_texts(DOES, &self.does, LONGEST_DOES, Shape::Line)?;
        if let Some(link) = self.why.values().chain(self.does.values()).find_map(|text| link_in(text)) {
            return Err(AboutError::Link(link.to_owned()));
        }
        let only_web = [
            ("hosts", self.hosts.is_empty()),
            ("does", self.does.is_empty()),
            ("methods", self.methods.is_empty()),
            ("headers", self.headers.is_empty()),
        ];
        if name != Permission::Web.name()
            && let Some((what, _)) = only_web.into_iter().find(|(_, is_empty)| !is_empty)
        {
            return Err(AboutError::OnlyWeb(name.to_owned(), what));
        }
        check_count("hosts", self.hosts.len(), MOST_HOSTS)?;
        if let Some(host) = self.hosts.iter().find(|host| !is_host(host)) {
            return Err(AboutError::Host(host.clone()));
        }
        check_count("headers", self.headers.len(), requests::MOST_HEADERS)?;
        let is_wrong = |header: &&String| !requests::is_header_name(header) || requests::is_forbidden_header(header);
        if let Some(header) = self.headers.iter().find(is_wrong) {
            return Err(AboutError::Header(header.clone()));
        }
        let headers: Vec<String> = self.headers.iter().map(|header| header.to_ascii_lowercase()).collect();
        let repeated = twice(&self.methods).map(|&method| method_name(method).to_owned()).or_else(|| twice(&headers).cloned());
        repeated.map_or(Ok(()), |repeated| Err(AboutError::Twice(repeated)))
    }
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= LONGEST_NAME && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl About {
    pub(crate) fn check_permissions(&self) -> Result<(), AboutError> {
        check_count("permissions", self.permissions.len(), MOST_PERMISSIONS)?;
        self.permissions.iter().try_for_each(|(name, reason)| {
            if is_name(name) { reason.check(name) } else { Err(AboutError::Permission(name.escape_debug().to_string())) }
        })
    }

    fn web(&self) -> Option<&Reason> {
        self.permissions.get(Permission::Web.name())
    }

    pub fn hosts(&self) -> &[String] {
        self.web().map(|web| web.hosts.as_slice()).unwrap_or_default()
    }

    pub fn network(&self) -> Network {
        let Some(web) = self.web() else { return Network::default() };
        Network::declared(web.hosts.clone(), web.methods.clone(), web.headers.clone())
    }

    pub fn why(&self, permission: Permission, language: &str) -> Option<&str> {
        let why = told(&self.permissions.get(permission.name())?.why, language).trim();
        (!why.is_empty()).then_some(why)
    }

    pub fn does(&self, language: &str) -> Option<&str> {
        let does = told(&self.web()?.does, language).trim();
        (!does.is_empty()).then_some(does)
    }

    pub fn undeclared(&self, used: &[Permission]) -> Vec<Permission> {
        let mut undeclared: Vec<Permission> =
            used.iter().copied().filter(|permission| !self.permissions.contains_key(permission.name())).collect();
        undeclared.sort_by_key(|permission| permission.name());
        undeclared
    }

    pub fn unused(&self, used: &[Permission]) -> Vec<&str> {
        let is_used = |name: &str| used.iter().any(|permission| permission.name() == name);
        self.permissions.keys().map(String::as_str).filter(|name| !is_used(name)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saying(name: &str, why: &str) -> About {
        let reason = Reason { why: [("en".to_owned(), why.to_owned())].into(), ..Reason::default() };
        About { id: "night-light".into(), version: "1.0.0".into(), permissions: [(name.to_owned(), reason)].into(), ..About::default() }
    }

    fn with(name: &str, reason: Reason) -> About {
        About { permissions: [(name.to_owned(), reason)].into(), ..saying("walk", "a") }
    }

    #[test]
    fn a_reason_is_a_short_line_that_leads_nowhere() {
        for why in
            ["To follow the leader", "Para seguir al líder, a 1.5 casillas…", "It counts them (e.g. 3).", "Why not?", "10:30 is late"]
        {
            assert_eq!(saying("walk", why).check(), Ok(()), "{why}");
        }
        for why in ["See https://x", "Go to example.com", "more:example.com/a", "(www.example.com)", "pip@example.com", "example。com"] {
            assert!(matches!(saying("walk", why).check(), Err(AboutError::Link(_))), "{why}");
        }
        for why in ["One\ntwo", "\u{202E}kniht", "a\u{200B}b", "One\u{2028}two", "a\u{0}", "\u{E0041}", "a\u{3164}"] {
            assert_eq!(saying("walk", why).check(), Err(AboutError::Unreadable("reason")), "{why:?}");
        }
        let long = "a".repeat(LONGEST_WHY + 1);
        assert_eq!(saying("walk", &long).check(), Err(AboutError::TooLong { what: "reason", most: LONGEST_WHY }));
        assert_eq!(saying("walk", " ").check(), Err(AboutError::Empty("reason")));
    }

    #[test]
    fn a_permission_of_a_later_version_is_not_a_reason_to_refuse_it_and_a_strange_one_is() {
        assert_eq!(saying("read_minds", "To know").check(), Ok(()));
        for name in ["", "Walk", "walk\n", "a b", "\u{202E}klaw"] {
            assert!(matches!(saying(name, "To know").check(), Err(AboutError::Permission(_))), "{name:?}");
        }
        let many = (0..=MOST_PERMISSIONS).map(|n| (format!("p{n}"), Reason::default())).collect();
        assert!(matches!(About { permissions: many, ..saying("walk", "a") }.check(), Err(AboutError::TooMany { .. })));
    }

    #[test]
    fn only_the_web_has_hosts_methods_headers_and_what_it_does() {
        let hosts = |host: &str| Reason { hosts: vec![host.to_owned()], ..Reason::default() };
        assert_eq!((with("web", hosts("example.com")).check(), with("web", hosts("example.com")).hosts().len()), (Ok(()), 1));
        assert_eq!(with("web", hosts("localhost")).check(), Err(AboutError::Host("localhost".into())));
        assert_eq!(with("walk", hosts("example.com")).check(), Err(AboutError::OnlyWeb("walk".into(), "hosts")));
        assert!(with("walk", hosts("example.com")).hosts().is_empty());
        let does = Reason { does: [("en".to_owned(), "Posts the log".to_owned())].into(), ..Reason::default() };
        assert_eq!(with("chat", does).check(), Err(AboutError::OnlyWeb("chat".into(), "does")));
        let methods = Reason { methods: vec![Method::Delete], ..Reason::default() };
        assert_eq!(with("furni", methods).check(), Err(AboutError::OnlyWeb("furni".into(), "methods")));
        let headers = Reason { headers: vec!["Authorization".into()], ..Reason::default() };
        assert_eq!(with("speak", headers).check(), Err(AboutError::OnlyWeb("speak".into(), "headers")));
    }

    #[test]
    fn the_web_says_what_it_does_there_in_a_line_and_writes_only_headers_that_can_go() {
        let web = |does: &str, methods: &[Method], headers: &[&str]| Reason {
            hosts: vec!["discord.com".into()],
            does: [("en".to_owned(), does.to_owned())].into(),
            methods: methods.to_vec(),
            headers: headers.iter().map(|&header| header.to_owned()).collect(),
            ..Reason::default()
        };
        let checked = |reason: Reason| with("web", reason).check();
        let bot = web("Posts each message in a channel of your server", &[Method::Get, Method::Delete], &["Authorization"]);
        assert_eq!(checked(bot.clone()), Ok(()));
        let about = with("web", bot);
        assert_eq!(
            about.network(),
            Network::declared(about.hosts().to_vec(), vec![Method::Get, Method::Delete], vec!["Authorization".into()])
        );
        assert_eq!((about.does("es"), saying("walk", "a").does("en")), (Some("Posts each message in a channel of your server"), None));
        assert_eq!(checked(web("See discord.com", &[], &[])), Err(AboutError::Link("discord.com".into())));
        assert_eq!(checked(web(&"a".repeat(LONGEST_DOES + 1), &[], &[])), Err(AboutError::TooLong { what: DOES, most: LONGEST_DOES }));
        assert_eq!(checked(web("Posts it", &[], &["Host"])), Err(AboutError::Header("Host".into())));
        assert_eq!(checked(web("Posts it", &[], &["X Key"])), Err(AboutError::Header("X Key".into())));
        assert_eq!(checked(web("Posts it", &[Method::Get, Method::Get], &[])), Err(AboutError::Twice("GET".into())));
        assert_eq!(checked(web("Posts it", &[], &["Authorization", "authorization"])), Err(AboutError::Twice("authorization".into())));
        assert_eq!(with("web", web("Posts it", &[], &[])).network().methods, requests::PLAIN_METHODS);
    }

    #[test]
    fn what_is_said_and_what_is_used_are_compared_both_ways() {
        let about = saying("walk", "To follow you");
        assert_eq!(about.undeclared(&[Permission::Walk, Permission::Chat]), [Permission::Chat]);
        assert_eq!((about.unused(&[Permission::Walk]), about.unused(&[Permission::Chat])), (vec![], vec!["walk"]));
        assert_eq!((about.why(Permission::Walk, "es"), about.why(Permission::Chat, "en")), (Some("To follow you"), None));
    }
}
