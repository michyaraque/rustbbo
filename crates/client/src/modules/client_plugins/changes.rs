use std::collections::BTreeSet;

use plugins::bubbles::Speaker;
use plugins::color::Color;

use crate::host::State;

const WHOLE: f64 = 100.0;
const MOST_USERS: usize = 1_000;
const LONGEST_NAME: usize = 100;
const SMALLEST: u32 = 50;
const LARGEST: u32 = 400;

#[derive(Debug, Clone, PartialEq)]
pub enum ChatChange {
    Size(u32),
    Ink(Option<Color>),
    Paper(Option<Color>),
    Quiet { speaker: Speaker, is_quiet: bool },
    QuietUser { name: String, is_quiet: bool },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatChanges {
    scale: Option<f64>,
    ink: Option<Color>,
    paper: Option<Color>,
    quiet: Vec<Speaker>,
    quiet_users: BTreeSet<String>,
}

impl ChatChanges {
    pub fn apply(&mut self, change: ChatChange) {
        match change {
            ChatChange::Size(percent) => {
                let percent = percent.clamp(SMALLEST, LARGEST);
                self.scale = Some(f64::from(percent) / WHOLE).filter(|scale| *scale != 1.0);
            }
            ChatChange::Ink(color) => self.ink = color,
            ChatChange::Paper(color) => self.paper = color,
            ChatChange::Quiet { speaker, is_quiet } => {
                self.quiet.retain(|known| *known != speaker);
                self.quiet.extend(is_quiet.then_some(speaker));
            }
            ChatChange::QuietUser { name, is_quiet: true } if self.quiet_users.len() >= MOST_USERS || name.len() > LONGEST_NAME => {
                log::warn!("a plugin quiets too many users");
            }
            ChatChange::QuietUser { name, is_quiet: true } => {
                self.quiet_users.insert(name.to_lowercase());
            }
            ChatChange::QuietUser { name, is_quiet: false } => {
                self.quiet_users.remove(&name.to_lowercase());
            }
        }
    }

    pub fn quiets_somebody(&self) -> bool {
        !self.quiet.is_empty() || !self.quiet_users.is_empty()
    }

    pub fn quiets(&self, speaker: Speaker, name: &str) -> bool {
        self.quiet.contains(&speaker) || (!self.quiet_users.is_empty() && self.quiet_users.contains(&name.to_lowercase()))
    }
}

pub fn settle<'a>(state: &mut State, all: impl Iterator<Item = &'a ChatChanges>) {
    let (mut scale, mut ink, mut paper) = (None, None, None);
    for changes in all {
        scale = changes.scale.or(scale);
        ink = changes.ink.or(ink);
        paper = changes.paper.or(paper);
    }
    state.chat_dress.scale = scale;
    state.chat_dress.ink = ink.map(|color| format!("0x{:06X}", color.number()).into());
    state.chat_dress.paper = paper.map(Color::number);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_plugin_quiets_can_be_heard_again() {
        let mut changes = ChatChanges::default();
        assert!(!changes.quiets_somebody());
        changes.apply(ChatChange::Quiet { speaker: Speaker::Pet, is_quiet: true });
        changes.apply(ChatChange::QuietUser { name: "Pip".into(), is_quiet: true });
        assert!(changes.quiets(Speaker::Pet, "Rex") && changes.quiets(Speaker::User, "PIP") && !changes.quiets(Speaker::User, "Ana"));
        changes.apply(ChatChange::Quiet { speaker: Speaker::Pet, is_quiet: false });
        changes.apply(ChatChange::QuietUser { name: "pip".into(), is_quiet: false });
        assert!(!changes.quiets_somebody());
    }

    #[test]
    fn the_chat_box_has_the_colour_of_the_last_plugin_that_paints_it() {
        let painted = |color| {
            let mut changes = ChatChanges::default();
            changes.apply(ChatChange::Paper(color));
            changes
        };
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        let state = &mut engine.state;
        settle(state, [painted(Some(Color::RED)), painted(Some(Color::GREEN)), painted(None)].iter());
        assert_eq!(state.chat_dress.paper, Some(Color::GREEN.number()));
        settle(state, [painted(None)].iter());
        assert_eq!(state.chat_dress.paper, None);
    }

    #[test]
    fn a_hundred_percent_is_the_size_of_the_player() {
        let mut changes = ChatChanges::default();
        changes.apply(ChatChange::Size(150));
        assert_eq!(changes.scale, Some(1.5));
        changes.apply(ChatChange::Size(9000));
        assert_eq!(changes.scale, Some(4.0));
        changes.apply(ChatChange::Size(100));
        assert_eq!(changes, ChatChanges::default());
    }
}
