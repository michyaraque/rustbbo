use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfhTopic {
    pub name: String,
    pub id: i32,
    pub consequence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfhCategory {
    pub name: String,
    pub topics: Vec<CfhTopic>,
}

impl CfhCategory {
    pub fn write(&self, w: &mut Writer) {
        w.str(&self.name).int(self.topics.len() as i32);
        for t in &self.topics {
            w.str(&t.name).int(t.id).str(&t.consequence);
        }
    }
}

pub fn parse_cfh_topics(r: &mut Reader) -> WireResult<Vec<CfhCategory>> {
    let count = r.int()?.max(0);
    let mut categories = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let name = r.string()?;
        let topic_count = r.int()?.max(0);
        let mut topics = Vec::with_capacity(topic_count as usize);
        for _ in 0..topic_count {
            topics.push(CfhTopic { name: r.string()?, id: r.int()?, consequence: r.string()? });
        }
        categories.push(CfhCategory { name, topics });
    }
    Ok(categories)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedChat {
    pub user_id: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelp {
    pub message: String,
    pub topic_id: i32,
    pub reported_user_id: i32,
    pub room_id: i32,
    pub chats: Vec<ReportedChat>,
    pub name: String,
    pub email: String,
}

impl Outgoing for CallForHelp {
    const NAME: &'static str = "CallForHelp";
    fn write(&self, w: &mut Writer) {
        w.str(&self.message).int(self.topic_id).int(self.reported_user_id).int(self.room_id).int(self.chats.len() as i32);
        for c in &self.chats {
            w.int(c.user_id).str(&c.text);
        }
        w.str(&self.name).str(&self.email);
    }
}

impl CallForHelp {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (message, topic_id, reported_user_id, room_id) = (r.string()?, r.int()?, r.int()?, r.int()?);
        let count = r.int()?.max(0);
        let mut chats = Vec::with_capacity(count as usize);
        for _ in 0..count {
            chats.push(ReportedChat { user_id: r.int()?, text: r.string()? });
        }
        Ok(Self { message, topic_id, reported_user_id, room_id, chats, name: r.string()?, email: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelpFromIM {
    pub message: String,
    pub topic_id: i32,
    pub reported_user_id: i32,
    pub chats: Vec<ReportedChat>,
    pub name: String,
    pub email: String,
}

impl Outgoing for CallForHelpFromIM {
    const NAME: &'static str = "CallForHelpFromIM";
    fn write(&self, w: &mut Writer) {
        w.str(&self.message).int(self.topic_id).int(self.reported_user_id).int(self.chats.len() as i32);
        for c in &self.chats {
            w.int(c.user_id).str(&c.text);
        }
        w.str(&self.name).str(&self.email);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelpFromForumThread {
    pub group_id: i32,
    pub thread_id: i32,
    pub topic_id: i32,
    pub message: String,
    pub name: String,
    pub email: String,
}

impl CallForHelpFromForumThread {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            group_id: r.int()?,
            thread_id: r.int()?,
            topic_id: r.int()?,
            message: r.string()?,
            name: r.string()?,
            email: r.string()?,
        })
    }
}

impl Outgoing for CallForHelpFromForumThread {
    const NAME: &'static str = "CallForHelpFromForumThread";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id).int(self.topic_id).str(&self.message).str(&self.name).str(&self.email);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelpFromForumMessage {
    pub group_id: i32,
    pub thread_id: i32,
    pub message_id: i32,
    pub topic_id: i32,
    pub message: String,
    pub name: String,
    pub email: String,
}

impl CallForHelpFromForumMessage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            group_id: r.int()?,
            thread_id: r.int()?,
            message_id: r.int()?,
            topic_id: r.int()?,
            message: r.string()?,
            name: r.string()?,
            email: r.string()?,
        })
    }
}

impl Outgoing for CallForHelpFromForumMessage {
    const NAME: &'static str = "CallForHelpFromForumMessage";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id).int(self.message_id).int(self.topic_id);
        w.str(&self.message).str(&self.name).str(&self.email);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatReviewSessionCreate {
    pub reported_user_id: i32,
    pub room_id: i32,
}

impl Outgoing for ChatReviewSessionCreate {
    const NAME: &'static str = "ChatReviewSessionCreate";
    fn write(&self, w: &mut Writer) {
        w.int(self.reported_user_id).int(self.room_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallForHelpResult {
    pub result: i32,
    pub message: String,
}

impl CallForHelpResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result: r.int()?, message: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.result).str(&self.message);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Useless,
    Abusive,
    Resolved,
}

impl CloseReason {
    pub fn from_wire(v: i32) -> Self {
        match v {
            1 => Self::Useless,
            2 => Self::Abusive,
            _ => Self::Resolved,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Useless => "useless",
            Self::Abusive => "abusive",
            Self::Resolved => "resolved",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueCloseNotification {
    pub reason: CloseReason,
    pub message: String,
}

impl IssueCloseNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { reason: CloseReason::from_wire(r.int()?), message: r.string()? })
    }
}

pub fn ticket_resolution_code(resolution: i32) -> &'static str {
    match resolution {
        0 | 1 => "valid",
        _ => "invalid",
    }
}

pub fn ticket_creation_code(result: i32) -> &'static str {
    match result {
        0 => "sent",
        1 => "blocked",
        2 => "nochat",
        3 => "alreadyreported",
        _ => "invalid",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn topics_round_trip() {
        let categories = vec![CfhCategory {
            name: "sexual".into(),
            topics: vec![CfhTopic { name: "sexual_webcam".into(), id: 7, consequence: "mods".into() }],
        }];
        let b = body(|w| {
            w.int(1);
            categories[0].write(w);
        });
        assert_eq!(parse_cfh_topics(&mut Reader::new(&b)).unwrap(), categories);
    }

    #[test]
    fn call_for_help_writes_chat_pairs() {
        let call = CallForHelp {
            message: "a long enough message".into(),
            topic_id: 3,
            reported_user_id: 9,
            room_id: 12,
            chats: vec![ReportedChat { user_id: 9, text: "hey".into() }, ReportedChat { user_id: 9, text: "you".into() }],
            name: String::new(),
            email: String::new(),
        };
        assert_eq!(CallForHelp::parse(&mut Reader::new(&body(|w| call.write(w)))).unwrap(), call);
    }

    #[test]
    fn forum_reports_survive_a_round_trip() {
        let (message, name, email) = ("a long enough message".to_owned(), String::new(), String::new());
        let thread = CallForHelpFromForumThread { group_id: 4, thread_id: 5, topic_id: 3, message, name, email };
        assert_eq!(CallForHelpFromForumThread::parse(&mut Reader::new(&body(|w| thread.write(w)))).unwrap(), thread);
        let (message, name, email) = ("a long enough message".to_owned(), "Someone".to_owned(), "someone@example.test".to_owned());
        let post = CallForHelpFromForumMessage { group_id: 4, thread_id: 5, message_id: 6, topic_id: 3, message, name, email };
        assert_eq!(CallForHelpFromForumMessage::parse(&mut Reader::new(&body(|w| post.write(w)))).unwrap(), post);
    }

    #[test]
    fn instant_message_reports_write_chat_pairs() {
        let call = CallForHelpFromIM {
            message: "message long enough".into(),
            topic_id: 4,
            reported_user_id: 8,
            chats: vec![ReportedChat { user_id: 8, text: "hi".into() }],
            name: String::new(),
            email: String::new(),
        };
        let b = body(|w| call.write(w));
        let mut r = Reader::new(&b);
        assert_eq!((r.string().unwrap(), r.int().unwrap(), r.int().unwrap(), r.int().unwrap()), ("message long enough".into(), 4, 8, 1));
        assert_eq!((r.int().unwrap(), r.string().unwrap()), (8, "hi".to_string()));
    }

    #[test]
    fn ticket_codes_follow_the_reference() {
        assert_eq!((ticket_resolution_code(1), ticket_resolution_code(2)), ("valid", "invalid"));
        assert_eq!((ticket_creation_code(0), ticket_creation_code(3), ticket_creation_code(9)), ("sent", "alreadyreported", "invalid"));
        assert_eq!(CloseReason::from_wire(2).key(), "abusive");
        assert_eq!(CloseReason::from_wire(0).key(), "resolved");
    }
}
