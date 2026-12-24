use proto::messages::{
    ForumData, ForumMessage, ForumMessageUpdate, ForumSummary, ForumThread, ForumThreadUpdate, ForumThreads, ForumsList,
    NotificationDialog, ThreadMessages,
};
use proto::wire::{Reader, WireResult};

use super::groups::{DEMO_GROUP_BADGE, DEMO_GROUP_ID, DEMO_GROUP_NAME, FIGURES};
use super::room::Sink;

pub const HANDLED: [&str; 13] = [
    "GetUnreadForumsCount",
    "GetForumsList",
    "GetForumStats",
    "GetThreads",
    "GetThread",
    "GetMessages",
    "PostMessage",
    "UpdateThread",
    "ModerateThread",
    "ModerateMessage",
    "UpdateForumSettings",
    "UpdateForumReadMarker",
    "CallForHelpFromForumThread",
];
const OWN_ID: i32 = 1;
const OWN_NAME: &str = "Demo";
const PRIVATE_GROUP: i32 = 9;
const MY_FORUMS: i32 = 2;
const HOUR: i32 = 3600;
const LONG_THREAD: i32 = 26;
const POSTS: [&str; 5] = [
    "Welcome to the *builders forum*! Read the rules at example.com/rules, be _kind_ and ask @Alma when in doubt.",
    "I moved the sofa again. Does anybody know how to rotate it without waking the cat?",
    "> I moved the sofa again.\r> Does anybody know how to rotate it?\rHold the key and click, it _always_ works for me.\r\rAlso: never wake the cat.",
    "Here is a longer message to show how the text wraps inside of the list when the window is narrow, because a forum without long \
     messages would not be a real forum at all, would it?",
    "Agreed!",
];

struct DemoThread {
    thread: ForumThread,
    messages: Vec<ForumMessage>,
}

struct DemoForum {
    data: ForumData,
    threads: Vec<DemoThread>,
}

pub struct DemoForums {
    forums: Vec<DemoForum>,
    next_id: i32,
}

fn message(id: i32, index: i32) -> ForumMessage {
    let authors = [(OWN_ID, OWN_NAME), (2, "Alma"), (3, "Nico"), (4, "Vera")];
    let slot = index as usize;
    let (author_id, name) = authors[slot % authors.len()];
    ForumMessage {
        message_id: id,
        message_index: index,
        author_id,
        author_name: name.into(),
        author_figure: FIGURES[slot % FIGURES.len()].into(),
        created_seconds_ago: (LONG_THREAD - index).max(1) * HOUR,
        text: POSTS[slot % POSTS.len()].into(),
        author_post_count: 12 + index,
        ..ForumMessage::default()
    }
}

fn thread(id: i32, header: &str, first: i32, count: i32, unread: i32) -> DemoThread {
    let messages: Vec<ForumMessage> = (0..count).map(|index| message(first + index, index)).collect();
    let thread = ForumThread {
        thread_id: id,
        author_id: 2,
        author_name: "Alma".into(),
        header: header.into(),
        created_seconds_ago: 30 * 24 * HOUR,
        messages: count,
        unread_messages: unread,
        last_message_id: first + count - 1,
        last_message_author_id: 3,
        last_message_author_name: "Nico".into(),
        last_message_seconds_ago: 90,
        ..ForumThread::default()
    };
    DemoThread { thread, messages }
}

fn summary(group_id: i32, name: &str, icon: &str, messages: i32, unread_messages: i32) -> ForumSummary {
    ForumSummary {
        group_id,
        name: name.into(),
        description: format!("{name} is an invented demo forum about sofas, cats and pixel rooms."),
        icon: icon.into(),
        total_threads: 1,
        leaderboard_score: 120,
        total_messages: messages,
        unread_messages,
        last_message_id: messages,
        last_message_author_id: 3,
        last_message_author_name: "Nico".into(),
        last_message_seconds_ago: 90,
    }
}

impl Default for DemoForums {
    fn default() -> Self {
        let mut threads = vec![
            thread(1, "Rules of the builders forum", 1, 1, 0),
            thread(2, "How do you rotate a sofa?", 2, LONG_THREAD, 5),
            thread(3, "A thread hidden by an administrator", 40, 2, 0),
            thread(4, "Pixel art of the week", 42, 3, 3),
        ];
        (threads[0].thread.sticky, threads[0].thread.locked) = (true, true);
        (threads[2].thread.state, threads[2].thread.admin_name) = (10, "Alma".into());
        threads[1].messages[3].state = 10;
        threads[1].messages[3].admin_name = "Alma".into();
        let own = ForumData {
            summary: ForumSummary { total_threads: 4, ..summary(DEMO_GROUP_ID, DEMO_GROUP_NAME, DEMO_GROUP_BADGE, 44, 8) },
            read_permissions: 0,
            post_message_permissions: 1,
            post_thread_permissions: 1,
            moderate_permissions: 2,
            can_change_settings: true,
            ..ForumData::default()
        };
        let public = ForumData {
            summary: summary(8, "Night Owls", "b02034s02044", 3, 0),
            post_message_error: "not_member".into(),
            post_thread_error: "not_member".into(),
            moderate_error: "not_admin".into(),
            ..ForumData::default()
        };
        let private = ForumData {
            summary: summary(PRIVATE_GROUP, "Quiet Club", "b03054s03064", 9, 0),
            read_error: "not_member".into(),
            ..public.clone()
        };
        let mut night = thread(5, "Late night music", 60, 3, 0);
        night.thread.locked = true;
        Self {
            forums: vec![
                DemoForum { data: own, threads },
                DemoForum { data: public, threads: vec![night] },
                DemoForum { data: private, threads: Vec::new() },
            ],
            next_id: 100,
        }
    }
}

fn wire<T>(value: WireResult<T>) -> Result<T, String> {
    value.map_err(|e| e.to_string())
}

fn ints<const N: usize>(r: &mut Reader) -> Result<[i32; N], String> {
    let mut values = [0; N];
    for value in &mut values {
        *value = wire(r.int())?;
    }
    Ok(values)
}

fn page<T: Clone>(items: &[T], start: i32, amount: i32) -> Vec<T> {
    items.iter().skip(start.max(0) as usize).take(amount.max(0) as usize).cloned().collect()
}

impl DemoForums {
    fn forum(&mut self, group_id: i32) -> Option<&mut DemoForum> {
        self.forums.iter_mut().find(|forum| forum.data.summary.group_id == group_id)
    }

    fn unread(&self) -> i32 {
        self.forums.iter().filter(|forum| forum.data.summary.unread_messages > 0).count() as i32
    }

    fn send_list(&self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let [list_code] = ints(r)?;
        let forums = self.forums.iter().filter(|forum| list_code != MY_FORUMS || forum.data.summary.group_id == DEMO_GROUP_ID);
        let forums: Vec<ForumSummary> = forums.map(|forum| forum.data.summary.clone()).collect();
        let list = ForumsList { list_code, total_amount: forums.len() as i32, start_index: 0, forums };
        out.send("ForumsList", |w| list.write(w))?;
        Ok(())
    }

    fn send_thread(&mut self, out: &mut impl Sink, event: &str, group_id: i32, thread_id: i32) -> Result<(), String> {
        let found = self.forum(group_id).and_then(|forum| forum.threads.iter().find(|known| known.thread.thread_id == thread_id));
        if let Some(known) = found {
            let update = ForumThreadUpdate { group_id, thread: known.thread.clone() };
            out.send(event, |w| update.write(w))?;
        }
        Ok(())
    }

    fn post(&mut self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let [group_id, thread_id] = ints(r)?;
        let (subject, text) = (wire(r.string())?, wire(r.string())?);
        let id = self.next_id;
        self.next_id += 1;
        let Some(forum) = self.forum(group_id) else { return Ok(()) };
        forum.data.summary.total_messages += 1;
        let own = |index: i32| ForumMessage {
            author_id: OWN_ID,
            author_name: OWN_NAME.into(),
            created_seconds_ago: 1,
            text: text.clone(),
            message_id: id,
            message_index: index,
            ..message(id, 0)
        };
        if thread_id == 0 {
            let mut started = thread(id, &subject, id, 0, 0);
            started.messages.push(own(0));
            let own_thread = &mut started.thread;
            (own_thread.messages, own_thread.last_message_id, own_thread.created_seconds_ago) = (1, id, 1);
            (own_thread.author_name, own_thread.last_message_author_name) = (OWN_NAME.into(), OWN_NAME.into());
            forum.threads.insert(1.min(forum.threads.len()), started);
            forum.data.summary.total_threads += 1;
            self.send_thread(out, "PostThread", group_id, id)?;
        } else if let Some(known) = forum.threads.iter_mut().find(|known| known.thread.thread_id == thread_id) {
            let message = own(known.messages.len() as i32);
            known.messages.push(message.clone());
            known.thread.messages += 1;
            known.thread.last_message_id = id;
            let thread = ForumThreadUpdate { group_id, thread: known.thread.clone() };
            out.send("UpdateThread", |w| thread.write(w))?;
            let update = ForumMessageUpdate { group_id, thread_id, message };
            out.send("PostMessage", |w| update.write(w))?;
        }
        Ok(())
    }

    fn moderate_message(&mut self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let [group_id, thread_id, message_id, state] = ints(r)?;
        let thread = self.forum(group_id).and_then(|forum| forum.threads.iter_mut().find(|known| known.thread.thread_id == thread_id));
        if let Some(message) = thread.and_then(|thread| thread.messages.iter_mut().find(|known| known.message_id == message_id)) {
            (message.state, message.admin_name) = (state as i8, OWN_NAME.into());
            let update = ForumMessageUpdate { group_id, thread_id, message: message.clone() };
            out.send("UpdateMessage", |w| update.write(w))?;
        }
        Ok(())
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetUnreadForumsCount" => {
                let unread = self.unread();
                out.send("UnreadForumsCount", |w| {
                    w.int(unread);
                })?;
            }
            "GetForumsList" => self.send_list(out, r)?,
            "GetForumStats" => {
                let [group_id] = ints(r)?;
                if let Some(forum) = self.forum(group_id) {
                    out.send("ForumData", |w| forum.data.write(w))?;
                }
            }
            "GetThreads" => {
                let [group_id, start_index, amount] = ints(r)?;
                let Some(forum) = self.forum(group_id) else { return Ok(()) };
                let threads: Vec<ForumThread> = forum.threads.iter().map(|known| known.thread.clone()).collect();
                let list = ForumThreads { group_id, start_index, threads: page(&threads, start_index, amount) };
                out.send("ForumThreads", |w| list.write(w))?;
            }
            "GetThread" => {
                let [group_id, thread_id] = ints(r)?;
                self.send_thread(out, "UpdateThread", group_id, thread_id)?;
            }
            "GetMessages" => {
                let [group_id, thread_id, start_index, amount] = ints(r)?;
                let found = self.forum(group_id).and_then(|forum| forum.threads.iter().find(|known| known.thread.thread_id == thread_id));
                let Some(known) = found else { return Ok(()) };
                let list = ThreadMessages { group_id, thread_id, start_index, messages: page(&known.messages, start_index, amount) };
                out.send("ThreadMessages", |w| list.write(w))?;
            }
            "PostMessage" => self.post(out, r)?,
            "UpdateThread" => {
                let [group_id, thread_id] = ints(r)?;
                let (sticky, locked) = (wire(r.bool())?, wire(r.bool())?);
                let forum = self.forum(group_id);
                if let Some(known) = forum.and_then(|forum| forum.threads.iter_mut().find(|known| known.thread.thread_id == thread_id)) {
                    (known.thread.sticky, known.thread.locked) = (sticky, locked);
                }
                self.send_thread(out, "UpdateThread", group_id, thread_id)?;
            }
            "ModerateThread" => {
                let [group_id, thread_id, state] = ints(r)?;
                let forum = self.forum(group_id);
                if let Some(known) = forum.and_then(|forum| forum.threads.iter_mut().find(|known| known.thread.thread_id == thread_id)) {
                    (known.thread.state, known.thread.admin_name) = (state as i8, OWN_NAME.into());
                }
                self.send_thread(out, "UpdateThread", group_id, thread_id)?;
            }
            "ModerateMessage" => self.moderate_message(out, r)?,
            "UpdateForumSettings" => {
                let [group_id, read, post_messages, post_threads, moderate] = ints(r)?;
                let Some(forum) = self.forum(group_id) else { return Ok(()) };
                let data = &mut forum.data;
                (data.read_permissions, data.post_message_permissions) = (read, post_messages);
                (data.post_thread_permissions, data.moderate_permissions) = (post_threads, moderate);
                out.send("ForumData", |w| data.write(w))?;
                let dialog = NotificationDialog { kind: "forums.forum_settings_updated".into(), parameters: Vec::new() };
                out.send("NotificationDialog", |w| dialog.write(w))?;
            }
            "UpdateForumReadMarker" => {
                let [count] = ints(r)?;
                for _ in 0..count.max(0) {
                    let [group_id, last] = ints(r)?;
                    let all = wire(r.bool())?;
                    if let Some(forum) = self.forum(group_id) {
                        let total = forum.data.summary.total_messages;
                        forum.data.summary.set_last_read_message_id(if all { total } else { last });
                    }
                }
            }
            _ => log::info!("demo hotel: a forum thread was reported"),
        }
        Ok(())
    }
}
