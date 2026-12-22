use proto::messages::MessageContent;

const COMBINE_WINDOW_MS: i64 = 600 * 1000;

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
    pub(super) fn notice(kind: EntryKind, text: String, now: i64) -> Self {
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

pub(super) fn combines(conversation: i32, newer: &ChatEntry, older: &ChatEntry) -> bool {
    let chat = matches!(newer.kind, EntryKind::Own | EntryKind::Other);
    let sender_ok = conversation > 0 || newer.kind == EntryKind::Own || older.sender_id == newer.sender_id;
    newer.kind == older.kind && chat && sender_ok && newer.sent_at < older.sent_at + COMBINE_WINDOW_MS
}
