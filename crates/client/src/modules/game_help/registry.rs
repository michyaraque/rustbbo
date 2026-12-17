use std::time::Duration;

const MAX_CHATS: usize = 120;
const CHATS_TO_PURGE: usize = 20;
const CHAT_AGE_UNIT_MS: u128 = 65500;
const MAX_CHAT_AGE_UNITS: u128 = 15;
const MAX_USERS: usize = 80;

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
