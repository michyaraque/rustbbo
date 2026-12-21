use ahash::AHashMap;
use proto::messages::{ForumListCode, ForumMessage, ForumSummary, ForumThread, ForumsList};

pub const PAGE_SIZE: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pages {
    pub current: i32,
    pub count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    First,
    Previous,
    Next,
    Last,
}

fn pages_for(items: i32) -> i32 {
    items.max(0).div_euclid(PAGE_SIZE) + i32::from(items.max(0) % PAGE_SIZE != 0)
}

impl Pages {
    pub fn new(items: i32, start: i32) -> Self {
        Self { current: pages_for(start), count: pages_for(items) }
    }

    pub fn turned(self, turn: Turn) -> Option<i32> {
        match turn {
            Turn::First => (self.current != 0).then_some(0),
            Turn::Previous => (self.current > 0).then(|| self.current - 1),
            Turn::Next => (self.current < self.count).then(|| self.current + 1),
            Turn::Last => (self.current < self.count).then(|| self.count - 1),
        }
    }

    pub fn has_previous(self) -> bool {
        self.current > 0
    }

    pub fn has_next(self) -> bool {
        self.current < self.count - 1
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadsPage {
    pub total: i32,
    pub start: i32,
    pub threads: Vec<ForumThread>,
}

impl ThreadsPage {
    pub fn find(&self, id: i32) -> Option<&ForumThread> {
        self.threads.iter().find(|thread| thread.thread_id == id)
    }

    pub fn replace(&mut self, thread: ForumThread) -> Option<usize> {
        let index = self.threads.iter().position(|known| known.thread_id == thread.thread_id)?;
        self.threads[index] = thread;
        Some(index)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessagesPage {
    pub thread_id: i32,
    pub start: i32,
    pub total: i32,
    pub messages: Vec<ForumMessage>,
}

impl MessagesPage {
    pub fn find(&self, id: i32) -> Option<&ForumMessage> {
        self.messages.iter().find(|message| message.message_id == id)
    }

    pub fn replace(&mut self, message: ForumMessage) -> Option<usize> {
        let index = self.messages.iter().position(|known| known.message_id == message.message_id)?;
        self.messages[index] = message;
        Some(index)
    }
}

pub fn is_own_list(list: &ForumsList) -> bool {
    ForumListCode::from_wire(list.list_code) == ForumListCode::MyForums
}

pub fn unread_forums(list: &ForumsList) -> i32 {
    list.forums.iter().filter(|forum| forum.unread_messages > 0).count() as i32
}

pub fn update_unread(list: &mut ForumsList, forum: &ForumSummary, last_read: i32) {
    if let Some(listed) = list.forums.iter_mut().find(|listed| listed.group_id == forum.group_id) {
        listed.update_from(forum);
        listed.set_last_read_message_id(last_read);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadMarks {
    pub latest_message: i32,
    last_index: AHashMap<i32, i32>,
}

impl ReadMarks {
    pub fn read(&mut self, message_id: i32, thread_id: i32, index: i32) -> bool {
        self.last_index.insert(thread_id, index);
        let newer = message_id > self.latest_message;
        self.latest_message = self.latest_message.max(message_id);
        newer
    }

    pub fn last_index(&self, thread: &ForumThread) -> i32 {
        self.last_index.get(&thread.thread_id).copied().unwrap_or(thread.messages - thread.unread_messages - 1)
    }

    pub fn unread(&self, thread: &ForumThread) -> i32 {
        thread.messages - self.last_index(thread) - 1
    }

    pub fn first_unread(&self, thread: &ForumThread) -> i32 {
        (self.last_index(thread) + 1).min(thread.messages - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_turn_within_their_bounds() {
        let first = Pages::new(45, 0);
        assert_eq!((first.current, first.count, first.has_previous(), first.has_next()), (0, 3, false, true));
        assert_eq!([Turn::First, Turn::Previous, Turn::Next, Turn::Last].map(|turn| first.turned(turn)), [None, None, Some(1), Some(2)]);
        let last = Pages::new(45, 40);
        assert_eq!((last.current, last.has_next(), last.turned(Turn::Previous)), (2, false, Some(1)));
        assert_eq!(Pages::new(40, 0).count, 2);
    }

    #[test]
    fn read_marks_replace_the_unread_count_of_a_thread() {
        let thread = ForumThread { thread_id: 5, messages: 10, unread_messages: 4, ..ForumThread::default() };
        let mut marks = ReadMarks::default();
        assert_eq!((marks.last_index(&thread), marks.unread(&thread), marks.first_unread(&thread)), (5, 4, 6));
        assert!(marks.read(80, 5, 9));
        assert_eq!((marks.unread(&thread), marks.first_unread(&thread)), (0, 9));
        assert!(!marks.read(70, 6, 1));
        assert_eq!(marks.latest_message, 80);
    }

    #[test]
    fn unread_forums_follow_the_open_forum() {
        let forum = |group_id, unread_messages| ForumSummary { group_id, total_messages: 9, unread_messages, ..ForumSummary::default() };
        let mut list = ForumsList { list_code: 2, total_amount: 2, start_index: 0, forums: vec![forum(1, 3), forum(2, 1)] };
        assert!(is_own_list(&list));
        assert_eq!(unread_forums(&list), 2);
        update_unread(&mut list, &forum(1, 3), 9);
        assert_eq!(unread_forums(&list), 1);
    }
}
