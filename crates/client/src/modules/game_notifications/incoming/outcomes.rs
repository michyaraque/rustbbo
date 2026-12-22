use crate::host::{Alert, AlertKind, AlertLink, FRANK, Notice};
use crate::session::notification::Notification;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Notify(Notification),
    Alert(Alert),
    Motd(Vec<String>),
    Enabled(bool),
    Popup(Popup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    pub title: String,
    pub message: String,
    pub image: String,
}

pub(super) fn returns(text: &str) -> String {
    text.replace("\\r", "\n")
}

pub(super) fn padded(value: i32) -> String {
    let text = format!("0{value}");
    text[text.len() - 2..].to_string()
}

pub(super) fn simple(title: &str, subtitle: &str, message: String) -> Outcome {
    Outcome::Alert(Alert { kind: AlertKind::Simple { subtitle: subtitle.into() }, title: title.into(), summary: message })
}

pub(super) fn from_frank(title: &str, message: String, notice: Notice) -> Outcome {
    let kind = AlertKind::Notice(Box::new(Notice { illustration: Some(FRANK), ..notice }));
    Outcome::Alert(Alert { kind, title: title.into(), summary: message })
}

pub(super) fn link(caption: &str, url: &str) -> Option<AlertLink> {
    (!url.is_empty()).then(|| AlertLink { caption: caption.into(), url: url.into() })
}

pub(super) fn alert(title: &str, message: String) -> Outcome {
    Outcome::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: message })
}
