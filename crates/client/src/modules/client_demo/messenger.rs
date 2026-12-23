use std::collections::BTreeSet;

use proto::messages::{
    AvatarSearchHit, AvatarSearchResults, ConsoleMessage, Friend, FriendChange, FriendListFragment, FriendRequest, HistoryEntry,
    MessageContent, MessageHistory, MessengerInit, RoomInvite, parse_decline, parse_id_list, write_friend_requests, write_friend_update,
};
use proto::wire::Reader;

use super::groups::{DEMO_GROUP_BADGE, DEMO_GROUP_ID, DEMO_GROUP_NAME};
use super::room::Sink;

const ME: (i32, &str, &str) = (1, "Demo", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62");
pub(super) const FRIENDS: &[(i32, &str, bool, &str)] = &[
    (2, "Alma", true, "hr-515-33.hd-600-1.ch-635-70.lg-716-66-62.sh-735-68"),
    (3, "Nico", true, "hr-893-45.hd-180-2.ch-210-66.lg-270-82.sh-290-80"),
    (4, "Vera", false, "hr-545-40.hd-600-10.ch-665-73.lg-695-73.sh-725-62"),
];
const GROUP_FRIEND: (i32, &str, bool, &str) = (-DEMO_GROUP_ID, DEMO_GROUP_NAME, true, DEMO_GROUP_BADGE);
const REQUESTS: &[(i32, &str, &str)] = &[(5, "Kira", "hr-890-45.hd-600-2.ch-660-82.lg-715-66.sh-725-62")];
const STRANGERS: &[(i32, &str, &str)] =
    &[(6, "Teo", "hr-100-61.hd-180-1.ch-215-82.lg-275-82.sh-295-62"), (7, "Lena", "hr-515-45.hd-600-1.ch-630-66.lg-700-82.sh-725-80")];
const HISTORY: &[(bool, &str, i32)] = &[(false, "hey, are you around?", 720), (true, "yes, building a room", 700)];
const LIMITS: (i32, i32, i32) = (300, 300, 1100);
const RETURN_COMMAND: &str = ":friendonline";
const RETURNING: i32 = 2;
const GREETING: &str = "hello";
const REPLY: &str = "hi! all good here, and you?";
const FOLLOW_HOTEL_VIEW: i32 = 2;

pub const COMPOSERS: [&str; 12] = [
    "MessengerInit",
    "SendHabbicon",
    "SetRelationshipStatus",
    "GetFriendRequests",
    "AcceptFriend",
    "DeclineFriend",
    "RemoveFriend",
    "Search",
    "FollowFriend",
    "SendMsg",
    "GetMessengerHistory",
    "FriendListUpdate",
];

fn friend(id: i32, name: &str, online: bool, figure: &str) -> Friend {
    Friend { id, name: name.into(), online, following_allowed: online && id > 0, figure: figure.into(), ..Friend::default() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Online,
    Offline,
}

pub struct DemoMessenger {
    friends: Vec<Friend>,
    requests: Vec<FriendRequest>,
    next_message: u32,
    /// The friends who have already written: they do not answer to everything.
    talking: BTreeSet<i32>,
}

impl Default for DemoMessenger {
    fn default() -> Self {
        Self {
            friends: FRIENDS.iter().chain(&[GROUP_FRIEND]).map(|&(id, name, online, figure)| friend(id, name, online, figure)).collect(),
            requests: REQUESTS
                .iter()
                .map(|&(id, name, figure)| FriendRequest { request_id: id, requester_name: name.into(), figure: figure.into() })
                .collect(),
            next_message: 0,
            talking: BTreeSet::new(),
        }
    }
}

impl DemoMessenger {
    pub fn handles(name: &str) -> bool {
        COMPOSERS.contains(&name)
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        if text.trim() != RETURN_COMMAND {
            return Ok(false);
        }
        let Some(friend) = self.friends.iter_mut().find(|friend| friend.id == RETURNING) else { return Ok(false) };
        for online in [false, true] {
            friend.online = online;
            let changes = [FriendChange::Updated(friend.clone())];
            out.send("FriendListUpdate", |w| write_friend_update(w, &changes))?;
        }
        Ok(true)
    }

    /// The friend the words are about, and what is left of them. When there is only one word that is nobody, it is what a friend
    /// says.
    fn named<'w>(&mut self, words: &'w str) -> Result<(&mut Friend, &'w str), String> {
        let (first, rest) = words.split_once(' ').unwrap_or((words, ""));
        if let Some(at) = self.friends.iter().position(|friend| friend.name.eq_ignore_ascii_case(first)) {
            return Ok((&mut self.friends[at], rest.trim_start()));
        }
        let names: Vec<&str> = self.friends.iter().filter(|friend| friend.id > 0).map(|friend| friend.name.as_str()).collect();
        let nobody = format!("{first} is not your friend here. Your friends are {}", names.join(", "));
        match self.friends.iter_mut().find(|friend| friend.id == RETURNING) {
            Some(friend) if rest.is_empty() => Ok((friend, words)),
            _ => Err(nobody),
        }
    }

    /// A friend comes to the hotel or leaves it. One who is already there leaves first.
    pub fn turn(&mut self, out: &mut impl Sink, words: &str, presence: Presence) -> Result<(), String> {
        let (friend, _) = self.named(words)?;
        let online = presence == Presence::Online;
        for now in [!online, online] {
            if friend.online != now {
                friend.online = now;
                let changes = [FriendChange::Updated(friend.clone())];
                out.send("FriendListUpdate", |w| write_friend_update(w, &changes))?;
            }
        }
        Ok(())
    }

    /// A friend writes to you.
    pub fn receive(&mut self, out: &mut impl Sink, words: &str) -> Result<(), String> {
        let message_id = self.message_id();
        let (friend, text) = self.named(words)?;
        let id = friend.id;
        let message = ConsoleMessage {
            chat_id: friend.id,
            content: MessageContent::Text(if text.is_empty() { GREETING } else { text }.to_owned()),
            seconds_since_sent: 0,
            message_id,
            confirmation_id: 0,
            sender_id: friend.id,
            sender_name: friend.name.clone(),
            sender_figure: friend.figure.clone(),
        };
        self.talking.insert(id);
        out.send("NewConsole", |w| message.write(w))
    }

    /// A friend invites you to a room.
    pub fn invite(&mut self, out: &mut impl Sink, words: &str) -> Result<(), String> {
        let (friend, text) = self.named(words)?;
        let invite = RoomInvite { sender_id: friend.id, text: if text.is_empty() { GREETING } else { text }.to_owned() };
        out.send("RoomInvite", |w| invite.write(w))
    }

    fn message_id(&mut self) -> String {
        self.next_message += 1;
        format!("demo-{}", self.next_message)
    }

    /// Delivers what you write. A friend answers the first time and then only when `message` says so.
    fn deliver(&mut self, out: &mut impl Sink, chat: i32, content: MessageContent, confirmation: i32) -> Result<(), String> {
        let (me, my_name, my_figure) = ME;
        let own = ConsoleMessage {
            chat_id: chat,
            content,
            seconds_since_sent: 0,
            message_id: self.message_id(),
            confirmation_id: confirmation,
            sender_id: me,
            sender_name: my_name.into(),
            sender_figure: my_figure.into(),
        };
        out.send("NewConsole", |w| own.write(w))?;
        let Some(friend) = self.friends.iter().find(|f| f.id == chat && f.online).cloned() else { return Ok(()) };
        if !self.talking.insert(chat) {
            return Ok(());
        }
        let reply = ConsoleMessage {
            chat_id: chat,
            content: MessageContent::Text(REPLY.to_owned()),
            seconds_since_sent: 0,
            message_id: self.message_id(),
            confirmation_id: 0,
            sender_id: friend.id,
            sender_name: friend.name,
            sender_figure: friend.figure,
        };
        out.send("NewConsole", |w| reply.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "MessengerInit" => {
                let (user, normal, extended) = LIMITS;
                let init = MessengerInit {
                    user_friend_limit: user,
                    normal_friend_limit: normal,
                    extended_friend_limit: extended,
                    categories: Vec::new(),
                };
                out.send("MessengerInit", |w| init.write(w))?;
                let fragment = FriendListFragment { total: 1, index: 0, friends: self.friends.clone() };
                out.send("FriendListFragment", |w| fragment.write(w))
            }
            "GetFriendRequests" => out.send("FriendRequests", |w| write_friend_requests(w, &self.requests)),
            "AcceptFriend" => {
                let ids = parse_id_list(r).unwrap_or_default();
                let accepted: Vec<FriendRequest> = self.requests.iter().filter(|q| ids.contains(&q.request_id)).cloned().collect();
                self.requests.retain(|q| !ids.contains(&q.request_id));
                let changes: Vec<FriendChange> = accepted
                    .into_iter()
                    .map(|q| {
                        let f = friend(q.request_id, &q.requester_name, true, &q.figure);
                        self.friends.push(f.clone());
                        FriendChange::Added(f)
                    })
                    .collect();
                out.send("FriendListUpdate", |w| write_friend_update(w, &changes))
            }
            "DeclineFriend" => {
                match parse_decline(r).unwrap_or(None) {
                    Some(ids) => self.requests.retain(|q| !ids.contains(&q.request_id)),
                    None => self.requests.clear(),
                }
                Ok(())
            }
            "RemoveFriend" => {
                let ids = parse_id_list(r).unwrap_or_default();
                self.friends.retain(|f| !ids.contains(&f.id));
                let changes: Vec<FriendChange> = ids.into_iter().map(FriendChange::Removed).collect();
                out.send("FriendListUpdate", |w| write_friend_update(w, &changes))
            }
            "SetRelationshipStatus" => {
                let (id, status) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                let Some(friend) = self.friends.iter_mut().find(|f| f.id == id) else { return Ok(()) };
                friend.relationship_status = status as i16;
                let changes = [FriendChange::Updated(friend.clone())];
                out.send("FriendListUpdate", |w| write_friend_update(w, &changes))
            }
            "Search" => {
                let query = r.string().unwrap_or_default().to_lowercase();
                let hit = |id: i32, name: &str, online: bool, figure: &str| AvatarSearchHit {
                    id,
                    name: name.into(),
                    motto: String::new(),
                    online,
                    can_follow: online,
                    gender: 0,
                    figure: figure.into(),
                    real_name: String::new(),
                };
                let results = AvatarSearchResults {
                    friends: self
                        .friends
                        .iter()
                        .filter(|f| f.name.to_lowercase().contains(&query))
                        .map(|f| hit(f.id, &f.name, f.online, &f.figure))
                        .collect(),
                    others: STRANGERS
                        .iter()
                        .chain(std::iter::once(&ME))
                        .filter(|(id, name, _)| name.to_lowercase().contains(&query) && !self.friends.iter().any(|f| f.id == *id))
                        .map(|&(id, name, figure)| hit(id, name, true, figure))
                        .collect(),
                };
                out.send("SearchResult", |w| results.write(w))
            }
            "FollowFriend" => out.send("FollowFriendFailed", |w| {
                w.int(FOLLOW_HOTEL_VIEW);
            }),
            "SendMsg" => {
                let (chat, text, confirmation) = (r.int().unwrap_or(0), r.string().unwrap_or_default(), r.int().unwrap_or(0));
                self.deliver(out, chat, MessageContent::Text(text), confirmation)
            }
            "SendHabbicon" => {
                let (chat, habbicon, confirmation) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
                self.deliver(out, chat, MessageContent::Habbicon(habbicon), confirmation)
            }
            "GetMessengerHistory" => {
                let (chat, before) = (r.int().unwrap_or(0), r.string().unwrap_or_default());
                let Some(friend) = self.friends.iter().find(|f| f.id == chat) else { return Ok(()) };
                let entries = if before.is_empty() {
                    HISTORY
                        .iter()
                        .enumerate()
                        .map(|(i, &(mine, text, ago))| {
                            let (id, name, figure) =
                                if mine { (ME.0, ME.1, ME.2) } else { (friend.id, friend.name.as_str(), friend.figure.as_str()) };
                            HistoryEntry {
                                sender_id: id,
                                sender_name: name.into(),
                                sender_figure: figure.into(),
                                content: MessageContent::Text(text.into()),
                                seconds_since_sent: ago,
                                message_id: format!("history-{chat}-{i}"),
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let history = MessageHistory { chat_id: chat, entries };
                out.send("ConsoleMessageHistory", |w| history.write(w))
            }
            "FriendListUpdate" => out.send("FriendListUpdate", |w| write_friend_update(w, &[])),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::wire::Writer;

    use super::*;

    #[derive(Default)]
    struct Names(Vec<String>);

    impl Sink for Names {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut bytes = Vec::new();
            body(&mut Writer::begin(&mut bytes, 0));
            self.0.push(name.to_string());
            Ok(())
        }
    }

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn accepting_a_request_adds_a_friend() {
        let mut demo = DemoMessenger::default();
        let mut out = Names::default();
        let ids = body(|w| proto::messages::write_id_list(w, &[5]));
        demo.handle(&mut out, "AcceptFriend", &mut Reader::new(&ids)).unwrap();
        assert_eq!(out.0, vec!["FriendListUpdate"]);
        assert!(demo.requests.is_empty() && demo.friends.iter().any(|f| f.id == 5));
    }

    #[test]
    fn messages_are_confirmed_and_answered_once_by_online_friends() {
        let mut demo = DemoMessenger::default();
        let mut out = Names::default();
        let online = body(|w| {
            w.int(2).str("hi").int(1);
        });
        demo.handle(&mut out, "SendMsg", &mut Reader::new(&online)).unwrap();
        let offline = body(|w| {
            w.int(4).str("hi").int(2);
        });
        demo.handle(&mut out, "SendMsg", &mut Reader::new(&offline)).unwrap();
        assert_eq!(out.0.len(), 3);
        demo.handle(&mut out, "SendMsg", &mut Reader::new(&online)).unwrap();
        assert_eq!(out.0.len(), 4, "a friend does not answer to everything");
    }

    #[test]
    fn a_friend_who_wrote_first_does_not_repeat_your_answer() {
        let mut demo = DemoMessenger::default();
        let mut out = Names::default();
        demo.receive(&mut out, "Nico hello").unwrap();
        let answer = body(|w| {
            w.int(3).str("later").int(1);
        });
        demo.handle(&mut out, "SendMsg", &mut Reader::new(&answer)).unwrap();
        assert_eq!(out.0.len(), 2);
        let nobody = demo.receive(&mut out, "Pip hello there").unwrap_err();
        assert_eq!(nobody, "Pip is not your friend here. Your friends are Alma, Nico, Vera");
        assert_eq!((demo.receive(&mut out, "hello"), out.0.len()), (Ok(()), 3));
    }
}
