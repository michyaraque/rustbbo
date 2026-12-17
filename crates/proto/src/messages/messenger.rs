use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessengerInit {
    pub user_friend_limit: i32,
    pub normal_friend_limit: i32,
    pub extended_friend_limit: i32,
    pub categories: Vec<(i32, String)>,
}

impl MessengerInit {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (user_friend_limit, normal_friend_limit, extended_friend_limit) = (r.int()?, r.int()?, r.int()?);
        let categories = (0..r.int()?.max(0)).map(|_| Ok((r.int()?, r.string()?))).collect::<WireResult<_>>()?;
        Ok(Self { user_friend_limit, normal_friend_limit, extended_friend_limit, categories })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_friend_limit).int(self.normal_friend_limit).int(self.extended_friend_limit).int(self.categories.len() as i32);
        for (id, name) in &self.categories {
            w.int(*id).str(name);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendRequest {
    pub request_id: i32,
    pub requester_name: String,
    pub figure: String,
}

impl FriendRequest {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { request_id: r.int()?, requester_name: r.string()?, figure: r.string()? })
    }

    pub fn requester_id(&self) -> i32 {
        self.request_id
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.request_id).str(&self.requester_name).str(&self.figure);
    }
}

pub fn parse_friend_requests(r: &mut Reader) -> WireResult<Vec<FriendRequest>> {
    r.int()?;
    (0..r.int()?.max(0)).map(|_| FriendRequest::parse(r)).collect()
}

pub fn write_friend_requests(w: &mut Writer, requests: &[FriendRequest]) {
    w.int(requests.len() as i32).int(requests.len() as i32);
    for q in requests {
        q.write(w);
    }
}

pub fn parse_accept_failures(r: &mut Reader) -> WireResult<Vec<(i32, i32)>> {
    (0..r.int()?.max(0)).map(|_| Ok((r.int()?, r.int()?))).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarSearchHit {
    pub id: i32,
    pub name: String,
    pub motto: String,
    pub online: bool,
    pub can_follow: bool,
    pub gender: i32,
    pub figure: String,
    pub real_name: String,
}

impl AvatarSearchHit {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, motto, online, can_follow) = (r.int()?, r.string()?, r.string()?, r.bool()?, r.bool()?);
        r.str()?;
        let (gender, figure, real_name) = (r.int()?, r.string()?, r.string()?);
        Ok(Self { id, name, motto, online, can_follow, gender, figure, real_name })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).str(&self.motto).bool(self.online).bool(self.can_follow).str("");
        w.int(self.gender).str(&self.figure).str(&self.real_name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AvatarSearchResults {
    pub friends: Vec<AvatarSearchHit>,
    pub others: Vec<AvatarSearchHit>,
}

impl AvatarSearchResults {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let friends = (0..r.int()?.max(0)).map(|_| AvatarSearchHit::parse(r)).collect::<WireResult<_>>()?;
        let others = (0..r.int()?.max(0)).map(|_| AvatarSearchHit::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { friends, others })
    }

    pub fn write(&self, w: &mut Writer) {
        for list in [&self.friends, &self.others] {
            w.int(list.len() as i32);
            for s in list {
                s.write(w);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageContent {
    Text(String),
    Habbicon(i32),
}

const CONTENT_TEXT: i32 = 0;
const CONTENT_HABBICON: i32 = 1;

impl MessageContent {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.int()? {
            CONTENT_TEXT => Self::Text(r.string()?),
            CONTENT_HABBICON => Self::Habbicon(r.int()?),
            _ => Self::Text(String::new()),
        })
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Text(text) => w.int(CONTENT_TEXT).str(text),
            Self::Habbicon(id) => w.int(CONTENT_HABBICON).int(*id),
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleMessage {
    pub chat_id: i32,
    pub content: MessageContent,
    pub seconds_since_sent: i32,
    pub message_id: String,
    pub confirmation_id: i32,
    pub sender_id: i32,
    pub sender_name: String,
    pub sender_figure: String,
}

impl ConsoleMessage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (chat_id, content, seconds_since_sent) = (r.int()?, MessageContent::parse(r)?, r.int()?);
        let (message_id, confirmation_id, sender_id) = (r.string()?, r.int()?, r.int()?);
        let (sender_name, sender_figure) = (r.string()?, r.string()?);
        Ok(Self { chat_id, content, seconds_since_sent, message_id, confirmation_id, sender_id, sender_name, sender_figure })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.chat_id);
        self.content.write(w);
        w.int(self.seconds_since_sent).str(&self.message_id).int(self.confirmation_id).int(self.sender_id);
        w.str(&self.sender_name).str(&self.sender_figure);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub sender_id: i32,
    pub sender_name: String,
    pub sender_figure: String,
    pub content: MessageContent,
    pub seconds_since_sent: i32,
    pub message_id: String,
}

impl HistoryEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (sender_id, sender_name, sender_figure) = (r.int()?, r.string()?, r.string()?);
        let (content, seconds_since_sent, message_id) = (MessageContent::parse(r)?, r.int()?, r.string()?);
        Ok(Self { sender_id, sender_name, sender_figure, content, seconds_since_sent, message_id })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.sender_id).str(&self.sender_name).str(&self.sender_figure);
        self.content.write(w);
        w.int(self.seconds_since_sent).str(&self.message_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageHistory {
    pub chat_id: i32,
    pub entries: Vec<HistoryEntry>,
}

impl MessageHistory {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let chat_id = r.int()?;
        let entries = (0..r.int()?.max(0)).map(|_| HistoryEntry::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { chat_id, entries })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.chat_id).int(self.entries.len() as i32);
        for e in &self.entries {
            e.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantMessageError {
    pub error_code: i32,
    pub user_id: i32,
    pub message: String,
}

impl InstantMessageError {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { error_code: r.int()?, user_id: r.int()?, message: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInvite {
    pub sender_id: i32,
    pub text: String,
}

impl RoomInvite {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { sender_id: r.int()?, text: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.sender_id).str(&self.text);
    }
}

pub fn parse_room_invite_error(r: &mut Reader) -> WireResult<(i32, Vec<i32>)> {
    let code = r.int()?;
    let failed = if r.remaining() > 0 { (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()? } else { Vec::new() };
    Ok((code, failed))
}

pub fn write_id_list(w: &mut Writer, ids: &[i32]) {
    w.int(ids.len() as i32);
    for id in ids {
        w.int(*id);
    }
}

pub fn parse_id_list(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn write_decline(w: &mut Writer, ids: &[i32]) {
    w.bool(ids.is_empty());
    write_id_list(w, ids);
}

pub fn parse_decline(r: &mut Reader) -> WireResult<Option<Vec<i32>>> {
    let all = r.bool()?;
    let ids = parse_id_list(r)?;
    Ok((!all).then_some(ids))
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
    fn messenger_init_and_requests_round_trip() {
        let init = MessengerInit {
            user_friend_limit: 300,
            normal_friend_limit: 300,
            extended_friend_limit: 1100,
            categories: vec![(3, "Pals".into())],
        };
        assert_eq!(MessengerInit::parse(&mut Reader::new(&body(|w| init.write(w)))).unwrap(), init);
        let requests = vec![FriendRequest { request_id: 9, requester_name: "Kai".into(), figure: "hd-180-1".into() }];
        let parsed = parse_friend_requests(&mut Reader::new(&body(|w| write_friend_requests(w, &requests)))).unwrap();
        assert_eq!((parsed[0].requester_id(), parsed), (9, requests));
    }

    #[test]
    fn search_results_round_trip() {
        let hit = |id: i32| AvatarSearchHit {
            id,
            name: format!("u{id}"),
            motto: String::new(),
            online: id % 2 == 0,
            can_follow: false,
            gender: 0,
            figure: "hd-180-1".into(),
            real_name: String::new(),
        };
        let results = AvatarSearchResults { friends: vec![hit(2)], others: vec![hit(5), hit(6)] };
        assert_eq!(AvatarSearchResults::parse(&mut Reader::new(&body(|w| results.write(w)))).unwrap(), results);
    }

    #[test]
    fn console_messages_and_history_round_trip() {
        let message = ConsoleMessage {
            chat_id: 4,
            content: MessageContent::Text("hey".into()),
            seconds_since_sent: 3,
            message_id: "m1".into(),
            confirmation_id: 0,
            sender_id: 4,
            sender_name: "Ivo".into(),
            sender_figure: "hd-180-1".into(),
        };
        assert_eq!(ConsoleMessage::parse(&mut Reader::new(&body(|w| message.write(w)))).unwrap(), message);
        let history = MessageHistory {
            chat_id: 4,
            entries: vec![HistoryEntry {
                sender_id: 1,
                sender_name: "Me".into(),
                sender_figure: String::new(),
                content: MessageContent::Habbicon(12),
                seconds_since_sent: 60,
                message_id: "m0".into(),
            }],
        };
        assert_eq!(MessageHistory::parse(&mut Reader::new(&body(|w| history.write(w)))).unwrap(), history);
    }

    #[test]
    fn declines_flag_all_when_empty() {
        assert_eq!(parse_decline(&mut Reader::new(&body(|w| write_decline(w, &[])))).unwrap(), None);
        assert_eq!(parse_decline(&mut Reader::new(&body(|w| write_decline(w, &[7, 8])))).unwrap(), Some(vec![7, 8]));
    }
}
