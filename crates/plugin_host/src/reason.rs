//! What a plugin declares that it wants to have access to, and why, in the words of its author.

use plugins::permission::Permission;
use serde::{Deserialize, Serialize};

use crate::about::{About, AboutError, Shape, Texts, check_count, check_texts, is_host, told};

/// The longest reason of a permission.
const LONGEST_WHY: usize = 120;
const MOST_HOSTS: usize = 20;
/// More than there will ever be: one of a later version is not known here.
const MOST_PERMISSIONS: usize = 100;
const LONGEST_NAME: usize = 40;
/// What reads as the dot of an address.
const DOTS: [char; 5] = ['.', '．', '。', '｡', '․'];

/// What the author of a plugin says of a permission it asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    /// Why it needs it, by language.
    #[serde(default, skip_serializing_if = "Texts::is_empty")]
    pub why: Texts,
    /// The hosts it can ask for pages, such as `example.com`. Only `web` has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
}

/// Whether it reads as the name of a page, such as `example.com`.
fn is_like_a_page(piece: &str) -> bool {
    let mut parts = piece.trim_matches(DOTS).rsplit(DOTS);
    let ends_like_one = parts.next().is_some_and(|last| last.chars().count() > 1 && last.chars().all(char::is_alphabetic));
    ends_like_one && parts.next().is_some_and(|before| !before.is_empty())
}

/// The first word of a text that leads somewhere: a page, or an email.
fn link_in(text: &str) -> Option<&str> {
    let is_apart = |letter: char| !letter.is_alphanumeric() && letter != '-' && !DOTS.contains(&letter);
    text.split_whitespace().find(|word| word.contains("://") || word.split(is_apart).any(is_like_a_page))
}

impl Reason {
    /// Checks what is said of a permission, which can come from anywhere.
    ///
    /// # Errors
    /// When the reason is too long, cannot be shown or leads somewhere, or when a host is not one.
    pub fn check(&self, name: &str) -> Result<(), AboutError> {
        check_texts("reason", &self.why, LONGEST_WHY, Shape::Line)?;
        if let Some(link) = self.why.values().find_map(|why| link_in(why)) {
            return Err(AboutError::Link(link.to_owned()));
        }
        if name != Permission::Web.name() && !self.hosts.is_empty() {
            return Err(AboutError::HostsWithoutWeb(name.to_owned()));
        }
        check_count("hosts", self.hosts.len(), MOST_HOSTS)?;
        self.hosts.iter().find(|host| !is_host(host)).map_or(Ok(()), |host| Err(AboutError::Host(host.clone())))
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

    /// The hosts it can ask for pages.
    pub fn hosts(&self) -> &[String] {
        self.permissions.get(Permission::Web.name()).map(|web| web.hosts.as_slice()).unwrap_or_default()
    }

    /// Why its author says that it needs a permission, in a language or in the main one.
    pub fn why(&self, permission: Permission, language: &str) -> Option<&str> {
        let why = told(&self.permissions.get(permission.name())?.why, language).trim();
        (!why.is_empty()).then_some(why)
    }

    /// What its program uses and it does not say, by name.
    pub fn undeclared(&self, used: &[Permission]) -> Vec<Permission> {
        let mut undeclared: Vec<Permission> =
            used.iter().copied().filter(|permission| !self.permissions.contains_key(permission.name())).collect();
        undeclared.sort_by_key(|permission| permission.name());
        undeclared
    }

    /// What it says and its program does not use.
    pub fn unused(&self, used: &[Permission]) -> Vec<&str> {
        let is_used = |name: &str| used.iter().any(|permission| permission.name() == name);
        self.permissions.keys().map(String::as_str).filter(|name| !is_used(name)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saying(name: &str, why: &str) -> About {
        let reason = Reason { why: [("en".to_owned(), why.to_owned())].into(), hosts: Vec::new() };
        About { id: "night-light".into(), version: "1.0.0".into(), permissions: [(name.to_owned(), reason)].into(), ..About::default() }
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
    fn only_the_web_has_hosts() {
        let with = |name: &str, host: &str| {
            let reason = Reason { why: Texts::new(), hosts: vec![host.to_owned()] };
            About { permissions: [(name.to_owned(), reason)].into(), ..saying("walk", "a") }
        };
        assert_eq!((with("web", "example.com").check(), with("web", "example.com").hosts().len()), (Ok(()), 1));
        assert_eq!(with("web", "localhost").check(), Err(AboutError::Host("localhost".into())));
        assert_eq!(with("walk", "example.com").check(), Err(AboutError::HostsWithoutWeb("walk".into())));
        assert!(with("walk", "example.com").hosts().is_empty());
    }

    #[test]
    fn what_is_said_and_what_is_used_are_compared_both_ways() {
        let about = saying("walk", "To follow you");
        assert_eq!(about.undeclared(&[Permission::Walk, Permission::Chat]), [Permission::Chat]);
        assert_eq!((about.unused(&[Permission::Walk]), about.unused(&[Permission::Chat])), (vec![], vec!["walk"]));
        assert_eq!((about.why(Permission::Walk, "es"), about.why(Permission::Chat, "en")), (Some("To follow you"), None));
    }
}
