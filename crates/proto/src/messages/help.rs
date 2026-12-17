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
}
