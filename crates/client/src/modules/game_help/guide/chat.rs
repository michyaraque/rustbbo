use proto::messages::GuideParty;
use ui::layout::Node;
use ui::param::INPUT_PROCESSOR;

use crate::host::State;
use crate::modules::game_help::panel::{AGO, Panel, friendly, template};
use crate::widgets::chat_bubble::{self, MESSAGE_REGION, NAME_REGION, Side};
use crate::widgets::composite::timestamp;

const LIST: &str = "chat_list";
const ITEMLIST: &str = "_ITEMLIST";
const ITEM: &str = "chat_";
const CONTENT: &str = "content";
const STAMP_INTERVAL: f64 = 60.0;
const STAMP_THRESHOLD: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    Requester,
    Guide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    System,
    Invitation { room_id: i32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bubble {
    pub speaker: Speaker,
    pub side: Side,
    pub kind: Kind,
    lines: Vec<String>,
    since: f64,
}

#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Notice(String),
    Reminder(String),
    Bubble(Bubble),
}

pub const FACES: [(Speaker, Side, &str); 4] = [
    (Speaker::Requester, Side::Left, "requester_left"),
    (Speaker::Requester, Side::Right, "requester_right"),
    (Speaker::Guide, Side::Left, "guide_left"),
    (Speaker::Guide, Side::Right, "guide_right"),
];

pub fn face_slot(speaker: Speaker, side: Side) -> usize {
    FACES.iter().position(|&(who, at, _)| (who, at) == (speaker, side)).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Profile(Speaker),
    Room(i32),
}

#[derive(Default)]
pub struct Log {
    entries: Vec<Entry>,
}

impl Log {
    pub fn notice(&mut self, text: String) {
        if !text.is_empty() {
            self.entries.push(Entry::Notice(text));
        }
    }

    pub fn reminder(&mut self, text: String) {
        if !text.is_empty() {
            self.entries.push(Entry::Reminder(text));
        }
    }

    pub fn say(&mut self, speaker: Speaker, side: Side, kind: Kind, text: String, now: f64) {
        if let Some(Entry::Bubble(last)) = self.entries.last_mut()
            && (last.speaker, last.kind, kind) == (speaker, Kind::Plain, Kind::Plain)
        {
            last.lines.push(text);
            return;
        }
        self.entries.push(Entry::Bubble(Bubble { speaker, side, kind, lines: vec![text], since: now }));
    }

    pub fn shows(&self, speaker: Speaker, side: Side) -> bool {
        self.entries.iter().any(|entry| matches!(entry, Entry::Bubble(bubble) if (bubble.speaker, bubble.side) == (speaker, side)))
    }

    pub fn click(&self, path: &[String]) -> Option<Click> {
        let index: usize = path.iter().find_map(|name| name.strip_prefix(ITEM)?.parse().ok())?;
        let Entry::Bubble(bubble) = self.entries.get(index)? else { return None };
        match (path.last()?.as_str(), bubble.kind) {
            (MESSAGE_REGION, Kind::Invitation { room_id }) => Some(Click::Room(room_id)),
            (NAME_REGION, _) => Some(Click::Profile(bubble.speaker)),
            (slot, _) if FACES.iter().any(|(.., name)| *name == slot) => Some(Click::Profile(bubble.speaker)),
            _ => None,
        }
    }
}

struct Templates {
    bubble: chat_bubble::Templates,
    wrapper: Node,
    notice: Node,
    reminder: Node,
}

pub struct Conversation {
    pub log: Log,
    templates: Templates,
    typing: bool,
    outdated: bool,
    stamped: f64,
}

fn list(panel: &mut Panel) -> Option<&mut Node> {
    panel.window.node_mut(LIST).and_then(|list| list.find_tag_mut(ITEMLIST))
}

impl Conversation {
    pub fn new(state: &mut State, now: f64) -> Option<Self> {
        let boot = state.boot.clone()?;
        let mut wrapper = template(state, "chat_msg")?;
        wrapper.kind = "container".into();
        let templates = Templates {
            bubble: chat_bubble::Templates::new(&boot.content.ui.messenger.chat_bubble.root),
            wrapper,
            notice: template(state, "chat_msg_notification")?,
            reminder: template(state, "chat_msg_reminder")?,
        };
        Some(Self { log: Log::default(), templates, typing: false, outdated: true, stamped: now })
    }

    pub fn update(&mut self) {
        self.outdated = true;
        self.typing = false;
    }

    pub fn show_typing(&mut self, panel: &mut Panel, typing: bool) {
        self.typing = typing;
        if let Some(label) = list(panel).and_then(|list| list.children.last_mut()) {
            label.blend = f32::from(u8::from(typing));
        }
    }

    fn node(&self, state: &State, index: usize, entry: &Entry, parties: (&GuideParty, &GuideParty), now: f64) -> Node {
        let text = |template: &Node, text: &str| {
            let mut node = template.clone();
            if let Some(content) = node.find_mut(CONTENT) {
                text.clone_into(&mut content.caption);
            }
            node
        };
        let bubble = match entry {
            Entry::Notice(notice) => return text(&self.templates.notice, notice),
            Entry::Reminder(reminder) => return text(&self.templates.reminder, reminder),
            Entry::Bubble(bubble) => bubble,
        };
        let width = self.templates.wrapper.rect.w;
        let slot = FACES[face_slot(bubble.speaker, bubble.side)].2;
        let mut stamp = timestamp();
        stamp.caption = friendly(state, now - bubble.since, AGO, STAMP_THRESHOLD);
        let mut root = self.templates.bubble.build(chat_bubble::Bubble {
            slot: slot.to_owned(),
            name: &if bubble.speaker == Speaker::Guide { parties.1 } else { parties.0 }.name,
            side: bubble.side,
            width,
            offline: false,
            messages: bubble.lines.iter().map(|line| self.templates.bubble.text(line, width)).collect(),
            stamp,
        });
        if let Some(face) = root.find_mut(slot) {
            face.params |= INPUT_PROCESSOR;
        }
        if let Some(region) = root.find_mut(MESSAGE_REGION).filter(|_| matches!(bubble.kind, Kind::Invitation { .. })) {
            region.params |= INPUT_PROCESSOR;
        }
        let mut node = self.templates.wrapper.clone();
        node.name = format!("{ITEM}{index}").into();
        node.children = vec![root];
        node
    }

    pub fn render(&mut self, state: &mut State, panel: &mut Panel, parties: (&GuideParty, &GuideParty), now: f64) {
        let aged = now - self.stamped >= STAMP_INTERVAL;
        if !self.outdated && !aged {
            return;
        }
        let follow = std::mem::take(&mut self.outdated);
        self.stamped = now;
        let nodes: Vec<Node> =
            self.log.entries.iter().enumerate().map(|(index, entry)| self.node(state, index, entry, parties, now)).collect();
        if let Some(list) = list(panel) {
            let typing = list.children.pop();
            list.children = nodes;
            list.children.extend(typing);
        }
        panel.resettle();
        panel.settle(state);
        if let Some(list) = list(panel) {
            for item in list.children.iter_mut().filter(|item| item.name.starts_with(ITEM)) {
                if let Some(root) = item.children.first_mut() {
                    chat_bubble::fit(root);
                }
            }
        }
        panel.window.arrange();
        if let Some(list) = list(panel).filter(|_| follow) {
            list.scroll = (list.extent - list.rect.h).max(0);
        }
        panel.window.arrange();
        self.show_typing(panel, self.typing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_lines_of_one_speaker_share_a_bubble() {
        let mut log = Log::default();
        log.say(Speaker::Requester, Side::Left, Kind::System, "help me".into(), 0.0);
        log.say(Speaker::Requester, Side::Left, Kind::Plain, "please".into(), 1.0);
        log.say(Speaker::Requester, Side::Left, Kind::Plain, "now".into(), 2.0);
        log.say(Speaker::Guide, Side::Right, Kind::Plain, "coming".into(), 3.0);
        log.notice(String::new());
        assert_eq!(log.entries.len(), 3);
        assert!(matches!(&log.entries[1], Entry::Bubble(bubble) if bubble.lines == ["please", "now"]));
        assert!(log.shows(Speaker::Guide, Side::Right) && !log.shows(Speaker::Guide, Side::Left));
    }

    #[test]
    fn invitations_lead_to_the_room_and_names_to_the_profile() {
        let mut log = Log::default();
        log.say(Speaker::Guide, Side::Right, Kind::Invitation { room_id: 7 }, "come".into(), 0.0);
        let path = |last: &str| ["", LIST, "chat_0", last].map(str::to_owned);
        assert_eq!(log.click(&path(MESSAGE_REGION)), Some(Click::Room(7)));
        assert_eq!(log.click(&path(NAME_REGION)), Some(Click::Profile(Speaker::Guide)));
        assert_eq!(log.click(&path("guide_right")), Some(Click::Profile(Speaker::Guide)));
        assert_eq!(log.click(&path("post_time")), None);
        assert_eq!(FACES[face_slot(Speaker::Guide, Side::Right)].2, "guide_right");
    }
}
