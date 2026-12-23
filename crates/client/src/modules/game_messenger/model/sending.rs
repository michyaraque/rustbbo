use proto::messages::MessageContent;

use super::entry::{ChatEntry, EntryKind};
use super::transcript::Item;
use super::{Context, Conversations, NO_CONVERSATION, escape_external_keys};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    History { chat: i32, before: String },
    Message { chat: i32, text: String, confirmation: i32 },
    Habbicon { chat: i32, id: i32, confirmation: i32 },
    SentSound,
}

impl Conversations {
    pub(super) fn confirm(&mut self, message_id: String, content: MessageContent, confirmation: i32) {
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
        self.send_to(cx, self.current, text);
    }

    pub fn send_to(&mut self, cx: &Context, chat: i32, text: &str) {
        if text.is_empty() || !self.entries.contains_key(&chat) {
            return;
        }
        let confirmation = self.next_confirmation();
        self.outgoing.push(Outgoing::Message { chat, text: text.to_string(), confirmation });
        self.record_own(cx, chat, MessageContent::Text(escape_external_keys(text)), confirmation);
    }

    pub fn send_habbicon(&mut self, cx: &Context, id: i32) -> bool {
        if self.current == NO_CONVERSATION || id <= 0 {
            return false;
        }
        let (chat, confirmation) = (self.current, self.next_confirmation());
        self.outgoing.push(Outgoing::Habbicon { chat, id, confirmation });
        self.record_own(cx, chat, MessageContent::Habbicon(id), confirmation);
        true
    }

    fn next_confirmation(&mut self) -> i32 {
        let confirmation = self.next_confirmation;
        self.next_confirmation += 1;
        confirmation
    }

    fn is_first_message(&self, chat: i32) -> bool {
        match self.entries.get(&chat).map(Vec::as_slice) {
            None | Some([]) => true,
            Some([only]) => only.kind == EntryKind::Notification,
            Some(_) => false,
        }
    }

    fn record_own(&mut self, cx: &Context, chat: i32, message: MessageContent, awaiting: i32) {
        if self.is_first_message(chat) {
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
        self.record(cx, chat, entry, false);
    }
}
