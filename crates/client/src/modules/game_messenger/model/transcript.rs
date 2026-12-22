use proto::messages::{HistoryEntry, MessageContent};

use super::entry::{ChatEntry, EntryKind, combines};
use super::sending::Outgoing;
use super::{Context, Conversations};

const SCROLL_BACK_ITEM_COUNT: usize = 3;
const RENDER_MAX_MESSAGES: usize = 7;
const INITIAL_SCROLL_BACK_MULTIPLIER: usize = 3;
const HISTORY_REQUEST_THRESHOLD: usize = 40;
const HISTORY_COOLDOWN_MS: i64 = 4000;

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

impl Conversations {
    pub(super) fn record(&mut self, cx: &Context, id: i32, entry: ChatEntry, indicate: bool) {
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
