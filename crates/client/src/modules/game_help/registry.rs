use std::time::Duration;

const MAX_CHATS: usize = 120;
const CHATS_TO_PURGE: usize = 20;
const CHAT_AGE_UNIT_MS: u128 = 65500;
const MAX_CHAT_AGE_UNITS: u128 = 15;
const MAX_USERS: usize = 80;
const MAX_MESSAGES: usize = 20;
const MESSAGES_TO_PURGE: usize = 5;
const PURGE_EVERY: u32 = 3;
const GROUP_SENDER_SEPARATOR: char = ':';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatItem {
    pub index: u32,
    pub room_id: i32,
    pub room_name: String,
    pub user_id: i32,
    pub user_name: String,
    pub text: String,
    pub selected: bool,
    at: Duration,
}

#[derive(Debug, Default)]
pub struct ChatRegistry {
    items: Vec<ChatItem>,
    next: u32,
    pub hold_purges: bool,
}

pub struct ChatLine<'a> {
    pub room_id: i32,
    pub room_name: &'a str,
    pub user_id: i32,
    pub user_name: &'a str,
    pub text: &'a str,
}

impl ChatRegistry {
    pub fn add(&mut self, line: ChatLine, now: Duration) {
        self.items.push(ChatItem {
            index: self.next,
            room_id: line.room_id,
            room_name: line.room_name.to_string(),
            user_id: line.user_id,
            user_name: line.user_name.to_string(),
            text: line.text.to_string(),
            selected: false,
            at: now,
        });
        self.next = self.next.wrapping_add(1);
        self.purge(now);
    }

    fn purge(&mut self, now: Duration) {
        if self.hold_purges {
            return;
        }
        self.items.retain(|i| now.saturating_sub(i.at).as_millis() / CHAT_AGE_UNIT_MS <= MAX_CHAT_AGE_UNITS);
        if self.items.len() > MAX_CHATS {
            let keep = MAX_CHATS - CHATS_TO_PURGE;
            self.items.drain(..self.items.len() - keep);
        }
    }

    pub fn items(&self) -> &[ChatItem] {
        &self.items
    }

    pub fn by_user(&self, user_id: i32) -> impl Iterator<Item = &ChatItem> {
        self.items.iter().filter(move |i| i.user_id == user_id)
    }

    pub fn get_mut(&mut self, index: u32) -> Option<&mut ChatItem> {
        self.items.iter_mut().find(|i| i.index == index)
    }

    pub fn deselect(&mut self) {
        for i in &mut self.items {
            i.selected = false;
        }
    }

    pub fn selected(&self) -> impl Iterator<Item = &ChatItem> {
        self.items.iter().filter(|i| i.selected)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageItem {
    pub index: u32,
    pub user_id: i32,
    pub user_name: String,
    pub text: String,
    pub selected: bool,
    at: Duration,
}

impl MessageItem {
    pub fn reported_sender(&self) -> i32 {
        match self.user_id < 0 {
            true => self.user_name.split(GROUP_SENDER_SEPARATOR).next().and_then(|id| id.parse().ok()).unwrap_or(0),
            false => self.user_id,
        }
    }
}

#[derive(Debug, Default)]
pub struct MessageRegistry {
    chats: Vec<(i32, Vec<MessageItem>)>,
    next: u32,
    added: u32,
    pub hold_purges: bool,
}

impl MessageRegistry {
    pub fn add(&mut self, chat_id: i32, user_name: &str, text: &str, now: Duration) {
        let mut items = self.chats.iter().position(|(id, _)| *id == chat_id).map(|i| self.chats.remove(i).1).unwrap_or_default();
        items.push(MessageItem {
            index: self.next,
            user_id: chat_id,
            user_name: user_name.to_string(),
            text: text.to_string(),
            selected: false,
            at: now,
        });
        self.next = self.next.wrapping_add(1);
        self.chats.push((chat_id, items));
        self.added = self.added.wrapping_add(1);
        if self.added.is_multiple_of(PURGE_EVERY) {
            self.purge(now);
        }
    }

    fn purge(&mut self, now: Duration) {
        if self.hold_purges {
            return;
        }
        for (_, items) in &mut self.chats {
            items.retain(|i| now.saturating_sub(i.at).as_millis() / CHAT_AGE_UNIT_MS <= MAX_CHAT_AGE_UNITS);
            if items.len() > MAX_MESSAGES {
                items.drain(..items.len() - (MAX_MESSAGES - MESSAGES_TO_PURGE));
            }
        }
    }

    pub fn by_user(&self, chat_id: i32) -> &[MessageItem] {
        self.chats.iter().find(|(id, _)| *id == chat_id).map_or(&[], |(_, items)| items.as_slice())
    }

    pub fn get_mut(&mut self, chat_id: i32, index: u32) -> Option<&mut MessageItem> {
        self.chats.iter_mut().find(|(id, _)| *id == chat_id)?.1.iter_mut().find(|i| i.index == index)
    }

    pub fn deselect(&mut self) {
        for item in self.chats.iter_mut().flat_map(|(_, items)| items.iter_mut()) {
            item.selected = false;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEntry {
    pub user_id: i32,
    pub name: String,
    pub figure: String,
    pub room_id: i32,
    pub room_name: String,
}

#[derive(Debug, Default)]
pub struct UserRegistry {
    users: Vec<UserEntry>,
    room_id: i32,
    room_name: String,
    missing_room_name: Vec<i32>,
}

impl UserRegistry {
    pub fn register_room(&mut self, room_id: i32, room_name: &str) {
        self.room_id = room_id;
        self.room_name = room_name.to_string();
        if room_name.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.missing_room_name) {
            if let Some(u) = self.users.iter_mut().find(|u| u.user_id == id && u.room_id == room_id) {
                u.room_name = room_name.to_string();
            }
        }
    }

    pub fn register_user(&mut self, user_id: i32, name: &str, figure: &str) {
        self.users.retain(|u| u.user_id != user_id);
        if self.room_name.is_empty() {
            self.missing_room_name.push(user_id);
        }
        self.users.push(UserEntry {
            user_id,
            name: name.to_string(),
            figure: figure.to_string(),
            room_id: self.room_id,
            room_name: self.room_name.clone(),
        });
        if self.users.len() > MAX_USERS {
            self.users.drain(..self.users.len() - MAX_USERS);
        }
    }

    pub fn users(&self) -> &[UserEntry] {
        &self.users
    }

    pub fn get(&self, user_id: i32) -> Option<&UserEntry> {
        self.users.iter().find(|u| u.user_id == user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(user_id: i32, text: &str) -> ChatLine<'_> {
        ChatLine { room_id: 1, room_name: "Lobby", user_id, user_name: "someone", text }
    }

    #[test]
    fn old_and_excess_chat_lines_are_purged() {
        let mut chats = ChatRegistry::default();
        chats.add(line(2, "old"), Duration::ZERO);
        chats.add(line(2, "new"), Duration::from_millis(65500 * 16));
        assert_eq!(chats.items().iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), vec!["new"]);
        for n in 0..120 {
            chats.add(line(3, &n.to_string()), Duration::from_millis(65500 * 16));
        }
        assert_eq!(chats.items().len(), 100);
        assert_eq!(chats.by_user(3).next().map(|i| i.text.as_str()), Some("20"));
    }

    #[test]
    fn held_purges_keep_every_line() {
        let mut chats = ChatRegistry { hold_purges: true, ..ChatRegistry::default() };
        chats.add(line(2, "old"), Duration::ZERO);
        chats.add(line(2, "new"), Duration::from_secs(3600));
        assert_eq!(chats.items().len(), 2);
    }

    #[test]
    fn instant_messages_are_kept_per_conversation_and_purged_every_third_add() {
        let mut ims = MessageRegistry::default();
        ims.add(4, "Ada", "old", Duration::ZERO);
        ims.add(-7, "9:Bo", "group", Duration::ZERO);
        ims.add(4, "Ada", "new", Duration::from_millis(65500 * 16));
        assert_eq!(ims.by_user(4).iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), vec!["new"]);
        assert!(ims.by_user(-7).is_empty());
        ims.add(-7, "9:Bo", "again", Duration::from_millis(65500 * 16));
        assert_eq!(ims.by_user(-7)[0].reported_sender(), 9);
        assert_eq!(ims.by_user(4)[0].reported_sender(), 4);
        for n in 0..24 {
            ims.add(5, "Cy", &n.to_string(), Duration::from_millis(65500 * 16));
        }
        assert!(ims.by_user(5).len() <= MAX_MESSAGES);
        let index = ims.by_user(5)[0].index;
        ims.get_mut(5, index).unwrap().selected = true;
        ims.deselect();
        assert!(ims.by_user(5).iter().all(|i| !i.selected));
    }

    #[test]
    fn users_get_the_room_name_once_it_is_known() {
        let mut users = UserRegistry::default();
        users.register_room(9, "");
        users.register_user(4, "Ada", "hd-1");
        users.register_room(9, "Lobby");
        users.register_user(5, "Bo", "hd-2");
        users.register_user(4, "Ada", "hd-3");
        assert_eq!(users.users().iter().map(|u| (u.user_id, u.room_name.as_str())).collect::<Vec<_>>(), vec![(5, "Lobby"), (4, "Lobby")]);
        assert_eq!(users.get(4).map(|u| u.figure.as_str()), Some("hd-3"));
    }
}
