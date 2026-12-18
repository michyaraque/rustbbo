#![forbid(unsafe_code)]

pub mod components;
pub mod css;
pub mod document;
pub mod html;
pub mod layout;
pub mod style;
pub mod tags;
pub mod theme;

pub use components::Templates;
pub use document::Document;
pub use layout::Theme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Html(String),
    Css(String),
    Unsupported { property: String, value: String },
    UnknownTag(String),
    Layout(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Html(m) => write!(f, "html: {m}"),
            Error::Css(m) => write!(f, "css: {m}"),
            Error::Unsupported { property, value } => write!(f, "css: unsupported `{property}: {value}`"),
            Error::UnknownTag(t) => write!(f, "html: unknown tag <{t}>"),
            Error::Layout(m) => write!(f, "layout: {m}"),
        }
    }
}

impl std::error::Error for Error {}
