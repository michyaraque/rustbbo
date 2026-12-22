use ahash::{AHashMap, AHashSet};
use proto::messages::{ConsoleMessage, Friend, HistoryEntry, MessageContent};

pub const NO_CONVERSATION: i32 = -1;
const COMBINE_WINDOW_MS: i64 = 600 * 1000;
const SCROLL_BACK_ITEM_COUNT: usize = 3;
const RENDER_MAX_MESSAGES: usize = 7;
const INITIAL_SCROLL_BACK_MULTIPLIER: usize = 3;
const HISTORY_REQUEST_THRESHOLD: usize = 40;
const HISTORY_COOLDOWN_MS: i64 = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Own,
    Other,
    Notification,
    Info,
    Invitation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatEntry {
    pub kind: EntryKind,
    pub message: MessageContent,
    pub sent_at: i64,
    pub sender_id: i32,
    pub sender_name: String,
    pub sender_figure: String,
    pub message_id: String,
    pub awaiting: i32,
}

impl ChatEntry {
    fn notice(kind: EntryKind, text: String, now: i64) -> Self {
        Self {
            kind,
            message: MessageContent::Text(text),
            sent_at: now,
            sender_id: 0,
            sender_name: String::new(),
            sender_figure: String::new(),
            message_id: String::new(),
            awaiting: 0,
        }
    }

    pub fn text(&self) -> &str {
        match &self.message {
            MessageContent::Text(t) => t,
            MessageContent::Habbicon(_) => "",
        }
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    pub own: bool,
    pub sender_id: i32,
    pub name: String,
    pub figure: String,
    pub messages: Vec<(MessageContent, i32)>,
    pub timestamp: i64,
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Bubble(Bubble),
    Notification(String),
    Invitation(String),
    Info(String),
}

#[derive(Debug, Clone)]
pub struct Avatar {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub visible: bool,
    pub indicator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    History { chat: i32, before: String },
    Message { chat: i32, text: String, confirmation: i32 },
    Habbicon { chat: i32, id: i32, confirmation: i32 },
    SentSound,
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

fn combines(conversation: i32, newer: &ChatEntry, older: &ChatEntry) -> bool {
    let chat = matches!(newer.kind, EntryKind::Own | EntryKind::Other);
    let sender_ok = conversation > 0 || newer.kind == EntryKind::Own || older.sender_id == newer.sender_id;
    newer.kind == older.kind && chat && sender_ok && newer.sent_at < older.sent_at + COMBINE_WINDOW_MS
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

    fn confirm(&mut self, message_id: String, content: MessageContent, confirmation: i32) {
        let Some(entry) = self.entries.values_mut().flat_map(|e| e.iter_mut()).find(|e| e.awaiting == confirmation) else { return };
        entry.awaiting = 0;
        entry.message = content.clone();
        entry.message_id = message_id.clone();
        self.confirmed.insert(message_id);
        for item in &mut self.items {
            let Item::Bubble(b) = item else { continue };
            if let Some(m) = b.messages.iter_mut().find(|m| m.1 == confirmation) {
                *m = (content, 0);
                return;
            }
        }
    }

    pub fn send(&mut self, cx: &Context, text: &str) {
        if text.is_empty() {
            return;
        }
        let (chat, confirmation) = (self.current, self.next_confirmation());
        self.outgoing.push(Outgoing::Message { chat, text: text.to_string(), confirmation });
        self.record_own(cx, MessageContent::Text(escape_external_keys(text)), confirmation);
    }

    pub fn send_habbicon(&mut self, cx: &Context, id: i32) -> bool {
        if self.current == NO_CONVERSATION || id <= 0 {
            return false;
        }
        let (chat, confirmation) = (self.current, self.next_confirmation());
        self.outgoing.push(Outgoing::Habbicon { chat, id, confirmation });
        self.record_own(cx, MessageContent::Habbicon(id), confirmation);
        true
    }

    fn next_confirmation(&mut self) -> i32 {
        let confirmation = self.next_confirmation;
        self.next_confirmation += 1;
        confirmation
    }

    fn is_first_message(&self) -> bool {
        match self.entries.get(&self.current).map(Vec::as_slice) {
            None | Some([]) => true,
            Some([only]) => only.kind == EntryKind::Notification,
            Some(_) => false,
        }
    }

    fn record_own(&mut self, cx: &Context, message: MessageContent, awaiting: i32) {
        if self.is_first_message() {
            self.outgoing.push(Outgoing::SentSound);
        }
        let entry = ChatEntry {
            kind: EntryKind::Own,
            message,
            sent_at: cx.now,
            sender_id: cx.me.id,
            sender_name: cx.me.name.clone(),
            sender_figure: cx.me.figure.clone(),
            message_id: String::new(),
            awaiting,
        };
        self.record(cx, self.current, entry, false);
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

    fn record(&mut self, cx: &Context, id: i32, entry: ChatEntry, indicate: bool) {
        if !entry.message_id.is_empty() && !self.confirmed.insert(entry.message_id.clone()) {
            return;
        }
        if !self.entries.contains_key(&id) {
            if id <= 0 {
                return;
            }
            let sender = (entry.kind == EntryKind::Other).then_some(&entry);
            self.start(cx, id, false, sender);
        }
        let Some(list) = self.entries.get_mut(&id) else { return };
        let previous = list.last().cloned();
        list.push(entry.clone());
        if let Some(a) = self.avatar_mut(id) {
            a.visible = true;
        }
        if id == self.current {
            self.add_item(cx, &entry, previous.as_ref(), false);
            self.scroll_to_end = true;
            if !self.open && indicate {
                self.set_indicator(id, true);
            }
        } else {
            if indicate {
                self.set_indicator(id, true);
            }
            if self.visible_count() == 1 {
                self.select(cx, id);
            }
        }
    }

    fn add_item(&mut self, cx: &Context, entry: &ChatEntry, neighbour: Option<&ChatEntry>, prepend: bool) -> bool {
        if let Some(other) = neighbour {
            let combine = combines(self.current, entry, other);
            let target = if prepend { self.items.first_mut() } else { self.items.last_mut() };
            if combine && let Some(Item::Bubble(b)) = target {
                let message = (entry.message.clone(), entry.awaiting);
                if prepend {
                    b.messages.insert(0, message);
                } else {
                    b.messages.push(message);
                    b.timestamp = entry.sent_at;
                }
                return true;
            }
        }
        let item = self.item(cx, entry, prepend);
        if prepend {
            self.items.insert(0, item);
        } else {
            self.items.push(item);
        }
        false
    }

    fn item(&self, cx: &Context, entry: &ChatEntry, prepend: bool) -> Item {
        match entry.kind {
            EntryKind::Info => Item::Info(entry.text().to_string()),
            EntryKind::Notification => Item::Notification(entry.text().to_string()),
            EntryKind::Invitation => Item::Invitation(entry.text().to_string()),
            EntryKind::Other => Item::Bubble(Bubble {
                own: false,
                sender_id: entry.sender_id,
                name: entry.sender_name.clone(),
                figure: entry.sender_figure.clone(),
                messages: vec![(entry.message.clone(), 0)],
                timestamp: entry.sent_at,
                offline: false,
            }),
            EntryKind::Own => {
                let offline = !prepend && cx.peer(self.current).is_some_and(|p| !p.online && p.persisted);
                Item::Bubble(Bubble {
                    own: true,
                    sender_id: cx.me.id,
                    name: cx.me.name.clone(),
                    figure: cx.me.figure.clone(),
                    messages: vec![(entry.message.clone(), entry.awaiting)],
                    timestamp: entry.sent_at,
                    offline,
                })
            }
        }
    }

    pub fn scroll_back(&mut self, cx: &Context, initial: bool) {
        let Some(entries) = self.entries.get(&self.current).cloned() else {
            self.request_history(cx.now);
            return;
        };
        let end = self.first_rendered.unwrap_or(entries.len());
        let multiplier = if initial { INITIAL_SCROLL_BACK_MULTIPLIER } else { 1 };
        let (mut items, mut limited, mut messages) = (0, false, 0);
        let mut newer = self.first_rendered.and_then(|i| entries.get(i).cloned());
        for index in (0..end).rev() {
            let entry = &entries[index];
            if limited && newer.as_ref().is_none_or(|n| !combines(self.current, entry, n)) {
                break;
            }
            if !self.add_item(cx, entry, newer.as_ref(), true) {
                items += 1;
            }
            newer = Some(entry.clone());
            messages += 1;
            self.first_rendered = Some(index);
            if items >= SCROLL_BACK_ITEM_COUNT * multiplier {
                limited = true;
            }
            if messages >= RENDER_MAX_MESSAGES * multiplier {
                break;
            }
        }
        if self.first_rendered.is_none_or(|i| i < HISTORY_REQUEST_THRESHOLD) {
            self.request_history(cx.now);
        }
    }

    fn request_history(&mut self, now: i64) {
        let Some(entries) = self.entries.get(&self.current) else { return };
        let before = entries.first().map(|e| e.message_id.clone()).unwrap_or_default();
        if self.fetches.get(&self.current).is_some_and(|(id, at)| *id == before && at + HISTORY_COOLDOWN_MS > now) {
            return;
        }
        self.fetches.insert(self.current, (before.clone(), now));
        self.outgoing.push(Outgoing::History { chat: self.current, before });
    }

    pub fn history(&mut self, cx: &Context, chat: i32, history: Vec<HistoryEntry>) -> bool {
        let loaded: Vec<ChatEntry> = history
            .into_iter()
            .filter(|h| !self.confirmed.contains(&h.message_id))
            .map(|h| ChatEntry {
                kind: if h.sender_id == cx.me.id { EntryKind::Own } else { EntryKind::Other },
                message: h.content,
                sent_at: cx.now - h.seconds_since_sent as i64 * 1000,
                sender_id: h.sender_id,
                sender_name: h.sender_name,
                sender_figure: h.sender_figure,
                message_id: h.message_id,
                awaiting: 0,
            })
            .collect();
        if loaded.is_empty() {
            return false;
        }
        let count = loaded.len();
        let list = self.entries.entry(chat).or_default();
        list.splice(0..0, loaded);
        if chat != self.current {
            return false;
        }
        if let Some(first) = self.first_rendered.as_mut() {
            *first += count;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let bubbles: Vec<usize> = c.items.iter().filter_map(|i| if let Item::Bubble(b) = i { Some(b.messages.len()) } else { None }).collect();
        assert_eq!(bubbles, vec![1, 2]);
        assert_eq!(c.avatars[0].figure, "b01");
    }
}
