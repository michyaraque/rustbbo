use crate::wire::{Reader, WireError, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRecordKind {
    Simple,
    RoomChat,
    ImSession,
    ForumThread,
    ForumMessage,
    Selfie,
    Photo,
    Other(i8),
}

impl ChatRecordKind {
    pub fn from_wire(value: i8) -> Self {
        match value {
            0 => Self::Simple,
            1 => Self::RoomChat,
            2 => Self::ImSession,
            3 => Self::ForumThread,
            4 => Self::ForumMessage,
            5 => Self::Selfie,
            6 => Self::Photo,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i8 {
        match self {
            Self::Simple => 0,
            Self::RoomChat => 1,
            Self::ImSession => 2,
            Self::ForumThread => 3,
            Self::ForumMessage => 4,
            Self::Selfie => 5,
            Self::Photo => 6,
            Self::Other(other) => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatRecordContext {
    pub room_id: i32,
    pub room_name: String,
    pub group_id: i32,
    pub thread_id: i32,
    pub message_id: i32,
    pub message_index: i32,
    pub url: String,
    pub extra_data_id: String,
}

enum ContextValue {
    Flag,
    Number(i32),
    Text(String),
}

impl ContextValue {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        match r.byte()? {
            0 => r.bool().map(|_| Self::Flag),
            1 => r.int().map(Self::Number),
            2 => r.string().map(Self::Text),
            other => Err(WireError::Unsupported(other.into())),
        }
    }

    fn number(self) -> i32 {
        match self {
            Self::Number(number) => number,
            Self::Flag | Self::Text(_) => 0,
        }
    }

    fn text(self) -> String {
        match self {
            Self::Text(text) => text,
            Self::Number(number) => number.to_string(),
            Self::Flag => String::new(),
        }
    }
}

impl ChatRecordContext {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut context = Self::default();
        for _ in 0..r.short()? {
            let name = r.str()?;
            let value = ContextValue::parse(r)?;
            match &*name {
                "roomId" => context.room_id = value.number(),
                "roomName" => context.room_name = value.text(),
                "groupId" => context.group_id = value.number(),
                "threadId" => context.thread_id = value.number(),
                "messageId" => context.message_id = value.number(),
                "messageIndex" => context.message_index = value.number(),
                "url" => context.url = value.text(),
                "extraDataId" => context.extra_data_id = value.text(),
                _ => {}
            }
        }
        Ok(context)
    }

    fn write(&self, w: &mut Writer) {
        let numbers = [
            ("roomId", self.room_id),
            ("groupId", self.group_id),
            ("threadId", self.thread_id),
            ("messageId", self.message_id),
            ("messageIndex", self.message_index),
        ];
        let texts = [("roomName", &self.room_name), ("url", &self.url), ("extraDataId", &self.extra_data_id)];
        w.short((numbers.len() + texts.len()) as i16);
        for (name, number) in numbers {
            w.str(name).byte(1).int(number);
        }
        for (name, text) in texts {
            w.str(name).byte(2).str(text);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub time: String,
    pub user_id: i32,
    pub user_name: String,
    pub text: String,
    pub highlighted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord {
    pub kind: ChatRecordKind,
    pub context: ChatRecordContext,
    pub lines: Vec<ChatLine>,
}

impl ChatRecord {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = ChatRecordKind::from_wire(r.byte()?);
        let context = ChatRecordContext::parse(r)?;
        let lines = (0..r.short()?)
            .map(|_| {
                Ok(ChatLine { time: r.string()?, user_id: r.int()?, user_name: r.string()?, text: r.string()?, highlighted: r.bool()? })
            })
            .collect::<WireResult<_>>()?;
        Ok(Self { kind, context, lines })
    }

    pub fn write(&self, w: &mut Writer) {
        w.byte(self.kind.to_wire());
        self.context.write(w);
        w.short(self.lines.len() as i16);
        for line in &self.lines {
            w.str(&line.time).int(line.user_id).str(&line.user_name).str(&line.text).bool(line.highlighted);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfhChatlog {
    pub call_id: i32,
    pub caller_id: i32,
    pub reported_id: i32,
    pub record_id: i32,
    pub record: ChatRecord,
}

impl CfhChatlog {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { call_id: r.int()?, caller_id: r.int()?, reported_id: r.int()?, record_id: r.int()?, record: ChatRecord::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.call_id).int(self.caller_id).int(self.reported_id).int(self.record_id);
        self.record.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserChatlog {
    pub user_id: i32,
    pub user_name: String,
    pub rooms: Vec<ChatRecord>,
}

impl UserChatlog {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (user_id, user_name) = (r.int()?, r.string()?);
        let rooms = (0..r.int()?).map(|_| ChatRecord::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { user_id, user_name, rooms })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.user_name).int(self.rooms.len() as i32);
        for room in &self.rooms {
            room.write(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> ChatRecord {
        ChatRecord {
            kind: ChatRecordKind::RoomChat,
            context: ChatRecordContext { room_id: 12, room_name: "Lobby".into(), ..ChatRecordContext::default() },
            lines: vec![ChatLine { time: "10:15".into(), user_id: 3, user_name: "Alma".into(), text: "hi".into(), highlighted: true }],
        }
    }

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out.split_off(6)
    }

    #[test]
    fn chat_records_round_trip_inside_every_chatlog() {
        let evidence = CfhChatlog { call_id: 1, caller_id: 2, reported_id: 3, record_id: 4, record: record() };
        let bytes = body(|w| evidence.write(w));
        assert_eq!(CfhChatlog::parse(&mut Reader::new(&bytes)).unwrap(), evidence);
        let user = UserChatlog { user_id: 3, user_name: "Alma".into(), rooms: vec![record(), record()] };
        let bytes = body(|w| user.write(w));
        assert_eq!(UserChatlog::parse(&mut Reader::new(&bytes)).unwrap(), user);
    }

    #[test]
    fn unknown_context_values_are_skipped_and_unknown_types_rejected() {
        let bytes = body(|w| {
            w.byte(9).short(2).str("official").byte(0).bool(true).str("roomId").byte(1).int(8).short(0);
        });
        let parsed = ChatRecord::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((parsed.kind, parsed.context.room_id), (ChatRecordKind::Other(9), 8));
        let bytes = body(|w| {
            w.byte(1).short(1).str("roomId").byte(7).int(8).short(0);
        });
        assert!(ChatRecord::parse(&mut Reader::new(&bytes)).is_err());
    }
}
