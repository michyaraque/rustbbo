use std::collections::BTreeMap;

use plugins::hosts::SCHEME;
use plugins::phrases::MAIN_LANGUAGE;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::reason::Reason;

/// How many authors a plugin can name.
const MOST_AUTHORS: usize = 5;
/// The longest name of an author or of a plugin.
const LONGEST_NAME: usize = 40;
/// The longest line that says what a plugin does.
const LONGEST_DESCRIPTION: usize = 160;
/// The longest explanation of a plugin.
const LONGEST_DETAILS: usize = 2_000;
/// The longest text of what is new in a version.
const LONGEST_NEWS: usize = 500;

const LONGEST_ID: usize = 40;
const LONGEST_VERSION: usize = 30;
const LONGEST_HOST: usize = 253;
const LONGEST_PAGE: usize = 200;
const LONGEST_LINK: usize = 500;
const MOST_LANGUAGES: usize = 20;
const LONGEST_LANGUAGE: usize = 10;
const MOST_VERSIONS: usize = 40;
const PRIVATE_HOSTS: [&str; 5] = [".localhost", ".local", ".internal", ".lan", ".home.arpa"];

/// A text in several languages, by their code.
pub type Texts = BTreeMap<String, String>;

/// A text in a language or, when it is not written in it, in the main one or in any.
pub fn told<'t>(texts: &'t Texts, language: &str) -> &'t str {
    let text = texts.get(language).or_else(|| texts.get(MAIN_LANGUAGE)).or_else(|| texts.values().next());
    text.map(String::as_str).unwrap_or_default()
}

/// What a plugin is about, to find it in the shop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Chat,
    Rooms,
    Building,
    Trading,
    People,
    Looks,
    Windows,
    Sounds,
    Games,
    Tools,
}

impl Category {
    pub const ALL: [Self; 10] = [
        Self::Chat,
        Self::Rooms,
        Self::Building,
        Self::Trading,
        Self::People,
        Self::Looks,
        Self::Windows,
        Self::Sounds,
        Self::Games,
        Self::Tools,
    ];

    /// How it is written in `Cargo.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Rooms => "rooms",
            Self::Building => "building",
            Self::Trading => "trading",
            Self::People => "people",
            Self::Looks => "looks",
            Self::Windows => "windows",
            Self::Sounds => "sounds",
            Self::Games => "games",
            Self::Tools => "tools",
        }
    }

    pub fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.name() == name)
    }
}

/// One of a later version is not known here, and that is no reason to refuse the plugin.
fn known_category<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Category>, D::Error> {
    Ok(Value::deserialize(from)?.as_str().and_then(Category::of))
}

/// Who a plugin is. It comes from its `Cargo.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub id: String,
    pub version: String,
    pub name: Texts,
    /// What it does, in one line.
    #[serde(default)]
    pub description: Texts,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub icon: Option<String>,
    /// What it asks the player for, by the name of each permission, which may be one of a later version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub permissions: BTreeMap<String, Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "known_category")]
    pub category: Option<Category>,
    /// What it does, explained.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: Texts,
    /// What is new, by version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub news: BTreeMap<String, Texts>,
    /// The page of its author or of its code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// Why what a plugin says of itself is not shown to anybody.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AboutError {
    #[error("its name can only have lower case letters, numbers and dashes")]
    Id,
    #[error("{0} is not the name of a host")]
    Host(String),
    #[error("{0:?} is not the name of a permission")]
    Permission(String),
    #[error("{0} has hosts, and only web has them")]
    HostsWithoutWeb(String),
    #[error("the reason of a permission cannot lead anywhere, and {0:?} is a page or an email")]
    Link(String),
    #[error("{0:?} is not a page that can be opened: write it whole, such as https://example.com/my-plugin")]
    Page(String),
    #[error("{0:?} has an email: write only the name of the author")]
    Email(String),
    #[error("its {0} is empty")]
    Empty(&'static str),
    #[error("its {what} has more than {most} letters")]
    TooLong { what: &'static str, most: usize },
    #[error("its {what} has more than {most} of them")]
    TooMany { what: &'static str, most: usize },
    #[error("its {0} has characters that cannot be shown, or more than one line")]
    Unreadable(&'static str),
}

/// Whether a text can be of several lines.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Line,
    Paragraphs,
}

/// Characters that are not seen and change how the rest is read.
fn is_hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(letter, '\u{AD}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}')
        || matches!(letter, '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{E0000}'..='\u{E007F}')
}

fn check_text(what: &'static str, text: &str, most: usize, shape: Shape) -> Result<(), AboutError> {
    if text.trim().is_empty() {
        return Err(AboutError::Empty(what));
    }
    if text.chars().count() > most {
        return Err(AboutError::TooLong { what, most });
    }
    let is_strange = |letter: char| is_hidden(letter) && !(shape == Shape::Paragraphs && letter == '\n');
    if text.chars().any(is_strange) { Err(AboutError::Unreadable(what)) } else { Ok(()) }
}

pub(crate) fn check_count(what: &'static str, count: usize, most: usize) -> Result<(), AboutError> {
    if count > most { Err(AboutError::TooMany { what, most }) } else { Ok(()) }
}

pub(crate) fn check_texts(what: &'static str, texts: &Texts, most: usize, shape: Shape) -> Result<(), AboutError> {
    check_count(what, texts.len(), MOST_LANGUAGES)?;
    texts.keys().try_for_each(|language| check_text("language", language, LONGEST_LANGUAGE, Shape::Line))?;
    texts.values().try_for_each(|text| check_text(what, text, most, shape))
}

fn is_email(word: &str) -> bool {
    word.split_once('@').is_some_and(|(before, after)| !before.is_empty() && after.contains('.'))
}

/// Checks the name of an author.
///
/// # Errors
/// When it is empty, too long, cannot be shown or has an email.
pub fn check_author(author: &str) -> Result<(), AboutError> {
    check_text("author", author, LONGEST_NAME, Shape::Line)?;
    let words = author.split(|letter: char| letter.is_whitespace() || matches!(letter, '<' | '>' | '(' | ')'));
    if words.into_iter().any(is_email) { Err(AboutError::Email(author.to_owned())) } else { Ok(()) }
}

/// Whether it can be the name of a plugin and of its file.
pub fn is_id(id: &str) -> bool {
    let is_plain = id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    is_plain && !id.is_empty() && id.len() <= LONGEST_ID && !id.starts_with('-') && !id.ends_with('-')
}

pub(crate) fn is_host(host: &str) -> bool {
    let is_label = |label: &str| {
        let is_plain = label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        is_plain && !label.is_empty() && !label.starts_with('-') && !label.ends_with('-')
    };
    let ends_like_a_name = host.rsplit('.').next().is_some_and(|last| last.len() > 1 && !last.starts_with(|c: char| c.is_ascii_digit()));
    let is_private = PRIVATE_HOSTS.iter().any(|private| host.ends_with(private));
    host.len() <= LONGEST_HOST && host.contains('.') && host.split('.').all(is_label) && ends_like_a_name && !is_private
}

/// Whether a player can be taken to an address: a secure one of the internet, without a user, a port or anything that hides where it goes.
pub fn is_page(address: &str) -> bool {
    let is_plain = address
        .bytes()
        .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}'));
    let host = address.strip_prefix(SCHEME).map(|rest| rest.split(['/', '?', '#']).next().unwrap_or_default());
    address.len() <= LONGEST_LINK && is_plain && host.is_some_and(is_host)
}

fn number_of(version: &str) -> Vec<u64> {
    version.split(['.', '-', '+']).map_while(|part| part.parse().ok()).collect()
}

impl About {
    /// How it is called in a language.
    pub fn name_in(&self, language: &str) -> &str {
        Some(told(&self.name, language)).filter(|name| !name.trim().is_empty()).unwrap_or(&self.id)
    }

    /// Checks everything a plugin says of itself, which can come from anywhere.
    ///
    /// # Errors
    /// When something is too long, cannot be shown or leads where it should not.
    pub fn check(&self) -> Result<(), AboutError> {
        if !is_id(&self.id) {
            return Err(AboutError::Id);
        }
        check_text("version", &self.version, LONGEST_VERSION, Shape::Line)?;
        check_texts("name", &self.name, LONGEST_NAME, Shape::Line)?;
        check_texts("description", &self.description, LONGEST_DESCRIPTION, Shape::Line)?;
        check_texts("details", &self.details, LONGEST_DETAILS, Shape::Paragraphs)?;
        check_count("authors", self.authors.len(), MOST_AUTHORS)?;
        self.authors.iter().try_for_each(|author| check_author(author))?;
        check_count("news", self.news.len(), MOST_VERSIONS)?;
        for (version, news) in &self.news {
            check_text("version", version, LONGEST_VERSION, Shape::Line)?;
            check_texts("news", news, LONGEST_NEWS, Shape::Paragraphs)?;
        }
        self.check_permissions()?;
        match &self.page {
            Some(page) if page.len() > LONGEST_PAGE || !is_page(page) => Err(AboutError::Page(page.clone())),
            _ => Ok(()),
        }
    }

    /// What is new in each version, the last one first.
    pub fn latest_news(&self) -> Vec<(&str, &Texts)> {
        let mut news: Vec<_> = self.news.iter().map(|(version, texts)| (version.as_str(), texts)).collect();
        news.sort_by_cached_key(|(version, _)| std::cmp::Reverse(number_of(version)));
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Texts {
        [("en".to_owned(), text.to_owned())].into()
    }

    fn about() -> About {
        About {
            id: "night-light".into(),
            version: "1.0.0".into(),
            name: texts("Night light"),
            authors: vec!["Pip".into()],
            ..About::default()
        }
    }

    #[test]
    fn a_host_is_a_name_of_the_internet() {
        for host in ["example.com", "api.example.co.uk", "xn--bcher-kva.example"] {
            assert!(is_host(host), "{host}");
        }
        for host in [
            "localhost",
            "127.0.0.1",
            "a.localhost",
            "printer.local",
            "*.example.com",
            "example.com:80",
            "example.com/x",
            "[::1]",
            ".com",
            "a@b.com",
        ] {
            assert!(!is_host(host), "{host}");
        }
    }

    #[test]
    fn a_page_goes_where_it_says() {
        for page in ["https://example.com", "https://example.com/pip/night-light?a=b#c"] {
            assert!(is_page(page), "{page}");
        }
        for page in [
            "http://example.com",
            "javascript:alert(1)",
            "file:///etc/hosts",
            "https://example.com@other.example",
            "https://example.com:8080",
            "https://localhost/x",
            "https://example.com/a b",
            "https://example.com/\u{202E}moc",
            "https://example.com\\@other.example",
        ] {
            assert!(!is_page(page), "{page}");
        }
    }

    #[test]
    fn an_author_is_a_name_and_never_an_email() {
        for name in ["Pip", "@pip", "Pip & Alma", "Pip (Pixel Builders)"] {
            assert_eq!(check_author(name), Ok(()), "{name}");
        }
        for name in ["pip@example.com", "Pip <pip@example.com>", "Pip (pip@example.com)"] {
            assert_eq!(check_author(name), Err(AboutError::Email(name.into())));
        }
        assert_eq!(check_author("  "), Err(AboutError::Empty("author")));
        assert_eq!(check_author("Pip\nthe client"), Err(AboutError::Unreadable("author")));
        assert_eq!(check_author("\u{202E}piP"), Err(AboutError::Unreadable("author")));
    }

    #[test]
    fn what_is_too_long_is_refused_and_says_what_it_is() {
        assert_eq!(about().check(), Ok(()));
        let long = About { description: texts(&"a".repeat(LONGEST_DESCRIPTION + 1)), ..about() };
        assert_eq!(long.check(), Err(AboutError::TooLong { what: "description", most: LONGEST_DESCRIPTION }));
        let lines = About { description: texts("One\ntwo"), ..about() };
        assert_eq!(lines.check(), Err(AboutError::Unreadable("description")));
        assert_eq!(About { details: texts("One\n\ntwo"), ..about() }.check(), Ok(()));
        let news = (0..=MOST_VERSIONS).map(|n| (format!("1.0.{n}"), texts("It is faster"))).collect();
        assert_eq!(About { news, ..about() }.check(), Err(AboutError::TooMany { what: "news", most: MOST_VERSIONS }));
    }

    #[test]
    fn the_last_version_comes_first() {
        let news = ["1.9.0", "1.10.0", "0.9.0"].map(|version| (version.to_owned(), texts(version))).into();
        let about = About { news, ..about() };
        assert_eq!(about.latest_news().iter().map(|(version, _)| *version).collect::<Vec<_>>(), ["1.10.0", "1.9.0", "0.9.0"]);
    }

    #[test]
    fn a_category_of_a_later_version_is_not_a_reason_to_refuse_it() {
        let read = |category: &str| {
            let text = format!(r#"{{"id":"a","version":"1.0.0","name":{{"en":"A"}},"category":{category}}}"#);
            serde_json::from_str::<About>(&text).expect("a description").category
        };
        assert_eq!((read(r#""chat""#), read(r#""cooking""#), read("null")), (Some(Category::Chat), None, None));
        for category in Category::ALL {
            assert_eq!(serde_json::to_value(category).expect("its name"), category.name());
        }
    }
}
