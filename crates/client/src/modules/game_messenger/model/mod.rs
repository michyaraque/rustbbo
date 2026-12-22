mod entry;
mod sending;
mod transcript;

use ahash::{AHashMap, AHashSet};
use proto::messages::{ConsoleMessage, Friend};

pub use self::entry::{ChatEntry, EntryKind};
pub use self::sending::Outgoing;
pub use self::transcript::{Bubble, Item};

pub const NO_CONVERSATION: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub online: bool,
    pub persisted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub id: i32,
    pub name: String,
    pub figure: String,
}

#[derive(Debug, Clone)]
pub struct Avatar {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub visible: bool,
    pub indicator: bool,
}

#[derive(Debug, Default)]
pub struct Conversations {
    pub avatars: Vec<Avatar>,
    entries: AHashMap<i32, Vec<ChatEntry>>,
    pub current: i32,
    pub first_visible: usize,
    pub items: Vec<Item>,
    pub open: bool,
    moderation_shown: bool,
    next_confirmation: i32,
    confirmed: AHashSet<String>,
    fetches: AHashMap<i32, (String, i64)>,
    first_rendered: Option<usize>,
    pub outgoing: Vec<Outgoing>,
    pub scroll_to_end: bool,
}

pub struct Context<'a> {
    pub friends: &'a AHashMap<i32, Friend>,
    pub me: &'a Me,
    pub now: i64,
}

impl Context<'_> {
    pub fn peer(&self, id: i32) -> Option<Peer> {
        self.friends.get(&id).map(|f| Peer {
            id: f.id,
            name: f.name.clone(),
            figure: f.figure.clone(),
            online: f.online,
            persisted: f.persisted_message_user || f.pocket_user,
        })
    }
}

pub fn escape_external_keys(text: &str) -> String {
    if text.starts_with("${") { format!(" {text}") } else { text.to_string() }
}

impl Conversations {
    pub fn new() -> Self {
        Self { current: NO_CONVERSATION, next_confirmation: 1, ..Self::default() }
    }

    pub fn visible_count(&self) -> usize {
        self.avatars.iter().filter(|a| a.visible).count()
    }

    pub fn has_unread(&self) -> bool {
        self.avatars.iter().any(|a| a.visible && a.indicator)
    }

    fn avatar_mut(&mut self, id: i32) -> Option<&mut Avatar> {
        self.avatars.iter_mut().find(|a| a.id == id)
    }

    fn set_indicator(&mut self, id: i32, on: bool) {
        if let Some(a) = self.avatar_mut(id) {
            a.indicator = on;
        }
    }

    pub fn show(&mut self, force: bool) {
        if force || self.visible_count() > 0 {
            self.open = true;
        }
        if self.current != NO_CONVERSATION {
            let current = self.current;
            self.set_indicator(current, false);
        }
    }

    pub fn toggle(&mut self) {
        if self.open { self.open = false } else { self.show(false) }
    }

    pub fn start(&mut self, cx: &Context, id: i32, select: bool, sender: Option<&ChatEntry>) {
        if !self.entries.contains_key(&id) {
            self.entries.insert(id, Vec::new());
            if !self.moderation_shown {
                self.record(cx, id, ChatEntry::notice(EntryKind::Notification, "${messenger.moderationinfo}".into(), cx.now), false);
                self.moderation_shown = true;
            }
            let peer = cx.peer(id).or_else(|| {
                sender.map(|e| Peer {
                    id: e.sender_id,
                    name: e.sender_name.clone(),
                    figure: e.sender_figure.clone(),
                    online: true,
                    persisted: true,
                })
            });
            let Some(peer) = peer else {
                self.entries.remove(&id);
                return;
            };
            if !peer.online {
                self.record(
                    cx,
                    id,
                    ChatEntry::notice(EntryKind::Notification, "${messenger.notification.persisted_messages}".into(), cx.now),
                    false,
                );
            }
            self.avatars.push(Avatar { id, name: peer.name, figure: peer.figure, visible: true, indicator: false });
        }
        if select || !self.open {
            self.select(cx, id);
        }
    }

    pub fn select(&mut self, cx: &Context, id: i32) {
        self.current = id;
        if let Some(a) = self.avatar_mut(id) {
            a.visible = true;
            a.indicator = false;
        }
        self.items.clear();
        self.first_rendered = None;
        self.scroll_back(cx, true);
        self.scroll_to_end = true;
    }

    pub fn hide(&mut self, cx: &Context, id: i32) {
        if let Some(a) = self.avatar_mut(id) {
            a.visible = false;
        }
        if self.visible_count() == 0 {
            self.select(cx, NO_CONVERSATION);
            self.open = false;
        } else if let Some(first) = self.avatars.iter().find(|a| a.visible).map(|a| a.id) {
            self.first_visible = 0;
            self.select(cx, first);
        }
    }

    pub fn console_message(&mut self, cx: &Context, m: ConsoleMessage) {
        if m.confirmation_id > 0 {
            self.confirm(m.message_id, m.content, m.confirmation_id);
            return;
        }
        let entry = ChatEntry {
            kind: EntryKind::Other,
            message: m.content,
            sent_at: cx.now - m.seconds_since_sent as i64 * 1000,
            sender_id: m.sender_id,
            sender_name: m.sender_name,
            sender_figure: m.sender_figure,
            message_id: m.message_id,
            awaiting: 0,
        };
        self.record(cx, m.chat_id, entry, true);
    }

    pub fn notice(&mut self, cx: &Context, id: i32, kind: EntryKind, text: String, indicate: bool) {
        self.record(cx, id, ChatEntry::notice(kind, text, cx.now), indicate);
    }

    pub fn set_online(&mut self, cx: &Context, id: i32, online: bool) {
        if self.entries.contains_key(&id) {
            let text = if online { "${messenger.notification.online}" } else { "${messenger.notification.offline}" };
            self.notice(cx, id, EntryKind::Info, text.into(), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::MessageContent;

    fn me() -> Me {
        Me { id: 1, name: "Me".into(), figure: "hd-180-1".into() }
    }

    fn peers() -> AHashMap<i32, Friend> {
        [2, 3]
            .into_iter()
            .map(|id| (id, Friend { id, name: format!("p{id}"), online: id == 2, persisted_message_user: true, ..Friend::default() }))
            .collect()
    }

    fn message(chat: i32, text: &str, id: &str, confirmation: i32) -> ConsoleMessage {
        ConsoleMessage {
            chat_id: chat,
            content: MessageContent::Text(text.into()),
            seconds_since_sent: 0,
            message_id: id.into(),
            confirmation_id: confirmation,
            sender_id: chat,
            sender_name: format!("p{chat}"),
            sender_figure: String::new(),
        }
    }

    #[test]
    fn starting_a_conversation_shows_the_moderation_note_once() {
        let (me, now, friends) = (me(), 1_000_000, peers());
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        c.start(&cx, 2, true, None);
        c.start(&cx, 3, true, None);
        assert_eq!(c.visible_count(), 2);
        assert_eq!(c.current, 3);
        assert_eq!(c.items, vec![Item::Notification("${messenger.notification.persisted_messages}".into())]);
        c.select(&cx, 2);
        assert_eq!(c.items, vec![Item::Notification("${messenger.moderationinfo}".into())]);
    }

    #[test]
    fn messages_combine_and_strangers_need_sender_details() {
        let (me, now, friends) = (me(), 1_000_000, peers());
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        c.start(&cx, 2, true, None);
        c.console_message(&cx, message(2, "a", "m1", 0));
        c.console_message(&cx, message(2, "b", "m2", 0));
        c.console_message(&cx, message(2, "b", "m2", 0));
        let Item::Bubble(b) = &c.items[1] else { panic!("bubble") };
        assert_eq!(b.messages.len(), 2);
        c.start(&cx, 8, true, None);
        assert_eq!(c.visible_count(), 1);
        c.console_message(&cx, message(9, "x", "m3", 0));
        assert_eq!(c.visible_count(), 2);
    }

    #[test]
    fn own_messages_wait_for_confirmation() {
        let (me, now, friends) = (me(), 1_000_000, peers());
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        c.start(&cx, 2, true, None);
        c.outgoing.clear();
        c.send(&cx, "${x}");
        assert_eq!(c.outgoing, vec![Outgoing::Message { chat: 2, text: "${x}".into(), confirmation: 1 }, Outgoing::SentSound]);
        let Item::Bubble(b) = &c.items[1] else { panic!("bubble") };
        assert_eq!(b.messages[0], (MessageContent::Text(" ${x}".into()), 1));
        c.console_message(&cx, message(2, "ok", "m9", 1));
        let Item::Bubble(b) = &c.items[1] else { panic!("bubble") };
        assert_eq!(b.messages[0], (MessageContent::Text("ok".into()), 0));
    }

    #[test]
    fn unread_marks_background_conversations_and_history_is_requested_once() {
        let (me, now, friends) = (me(), 1_000_000, peers());
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        c.start(&cx, 2, true, None);
        assert_eq!(c.outgoing.iter().filter(|o| matches!(o, Outgoing::History { .. })).count(), 1);
        c.start(&cx, 3, true, None);
        c.console_message(&cx, message(2, "hi", "m1", 0));
        assert!(c.has_unread());
        c.select(&cx, 2);
        assert!(!c.has_unread());
        c.hide(&cx, 2);
        assert_eq!((c.current, c.visible_count()), (3, 1));
    }

    #[test]
    fn habbicons_are_sent_to_the_open_conversation_only() {
        let (me, now, friends) = (me(), 1_000_000, peers());
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        assert!(!c.send_habbicon(&cx, 4));
        c.start(&cx, 2, true, None);
        c.send(&cx, "hi");
        c.outgoing.clear();
        assert!(!c.send_habbicon(&cx, 0));
        assert!(c.send_habbicon(&cx, 4));
        assert_eq!(c.outgoing, vec![Outgoing::Habbicon { chat: 2, id: 4, confirmation: 2 }]);
        let Item::Bubble(b) = &c.items[1] else { panic!("bubble") };
        assert_eq!(b.messages[1], (MessageContent::Habbicon(4), 2));
    }

    #[test]
    fn group_conversations_open_from_the_friend_list_and_split_senders() {
        let (me, now) = (me(), 1_000_000);
        let group = Friend { id: -7, name: "Builders".into(), figure: "b01".into(), online: true, ..Friend::default() };
        let friends = AHashMap::from_iter([(group.id, group)]);
        let cx = Context { friends: &friends, me: &me, now };
        let mut c = Conversations::new();
        c.console_message(&cx, message(-7, "early", "m0", 0));
        assert_eq!(c.visible_count(), 0);
        c.start(&cx, -7, true, None);
        for (sender, id) in [(2, "m1"), (3, "m2"), (3, "m3")] {
            c.console_message(&cx, ConsoleMessage { sender_id: sender, ..message(-7, "x", id, 0) });
        }
        let bubbles: Vec<usize> =
            c.items.iter().filter_map(|i| if let Item::Bubble(b) = i { Some(b.messages.len()) } else { None }).collect();
        assert_eq!(bubbles, vec![1, 2]);
        assert_eq!(c.avatars[0].figure, "b01");
    }
}
