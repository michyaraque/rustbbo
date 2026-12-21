use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForumListCode {
    Active,
    Popular,
    MyForums,
    Other(i32),
}

impl ForumListCode {
    pub fn from_wire(value: i32) -> Self {
        match value {
            0 => Self::Active,
            1 => Self::Popular,
            2 => Self::MyForums,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Active => 0,
            Self::Popular => 1,
            Self::MyForums => 2,
            Self::Other(other) => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForumMessageState {
    Default,
    RestoredByAdmin,
    HiddenByAdmin,
    PermanentlyHiddenByMod,
    Other(i8),
}

impl ForumMessageState {
    pub fn from_wire(value: i8) -> Self {
        match value {
            0 => Self::Default,
            1 => Self::RestoredByAdmin,
            10 => Self::HiddenByAdmin,
            20 => Self::PermanentlyHiddenByMod,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i8 {
        match self {
            Self::Default => 0,
            Self::RestoredByAdmin => 1,
            Self::HiddenByAdmin => 10,
            Self::PermanentlyHiddenByMod => 20,
            Self::Other(other) => other,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumSummary {
    pub group_id: i32,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub total_threads: i32,
    pub leaderboard_score: i32,
    pub total_messages: i32,
    pub unread_messages: i32,
    pub last_message_id: i32,
    pub last_message_author_id: i32,
    pub last_message_author_name: String,
    pub last_message_seconds_ago: i32,
}

impl ForumSummary {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            group_id: r.int()?,
            name: r.string()?,
            description: r.string()?,
            icon: r.string()?,
            total_threads: r.int()?,
            leaderboard_score: r.int()?,
            total_messages: r.int()?,
            unread_messages: r.int()?,
            last_message_id: r.int()?,
            last_message_author_id: r.int()?,
            last_message_author_name: r.string()?,
            last_message_seconds_ago: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).str(&self.name).str(&self.description).str(&self.icon).int(self.total_threads);
        w.int(self.leaderboard_score).int(self.total_messages).int(self.unread_messages).int(self.last_message_id);
        w.int(self.last_message_author_id).str(&self.last_message_author_name).int(self.last_message_seconds_ago);
    }

    pub fn last_read_message_id(&self) -> i32 {
        self.total_messages - self.unread_messages
    }

    pub fn set_last_read_message_id(&mut self, id: i32) {
        self.unread_messages = (self.total_messages - id).max(0);
    }

    pub fn update_from(&mut self, other: &ForumSummary) {
        self.total_threads = other.total_threads;
        self.total_messages = other.total_messages;
        self.unread_messages = other.unread_messages;
        self.last_message_author_id = other.last_message_author_id;
        self.last_message_author_name.clone_from(&other.last_message_author_name);
        self.last_message_id = other.last_message_id;
        self.last_message_seconds_ago = other.last_message_seconds_ago;
    }

    pub fn add_new_thread(&mut self, thread: &ForumThread) {
        self.last_message_author_id = thread.last_message_author_id;
        self.last_message_author_name.clone_from(&thread.last_message_author_name);
        self.last_message_id = thread.last_message_id;
        self.last_message_seconds_ago = thread.last_message_seconds_ago;
        self.total_threads += 1;
        self.total_messages += 1;
        self.unread_messages = 0;
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumData {
    pub summary: ForumSummary,
    pub read_permissions: i32,
    pub post_message_permissions: i32,
    pub post_thread_permissions: i32,
    pub moderate_permissions: i32,
    pub read_error: String,
    pub post_message_error: String,
    pub post_thread_error: String,
    pub moderate_error: String,
    pub report_error: String,
    pub can_change_settings: bool,
    pub is_staff: bool,
}

impl ForumData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            summary: ForumSummary::parse(r)?,
            read_permissions: r.int()?,
            post_message_permissions: r.int()?,
            post_thread_permissions: r.int()?,
            moderate_permissions: r.int()?,
            read_error: r.string()?,
            post_message_error: r.string()?,
            post_thread_error: r.string()?,
            moderate_error: r.string()?,
            report_error: r.string()?,
            can_change_settings: r.bool()?,
            is_staff: r.bool()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        self.summary.write(w);
        w.int(self.read_permissions).int(self.post_message_permissions).int(self.post_thread_permissions).int(self.moderate_permissions);
        w.str(&self.read_error).str(&self.post_message_error).str(&self.post_thread_error).str(&self.moderate_error);
        w.str(&self.report_error).bool(self.can_change_settings).bool(self.is_staff);
    }

    pub fn can_read(&self) -> bool {
        self.read_error.is_empty()
    }

    pub fn can_post_message(&self) -> bool {
        self.post_message_error.is_empty()
    }

    pub fn can_post_thread(&self) -> bool {
        self.post_thread_error.is_empty()
    }

    pub fn can_report(&self) -> bool {
        self.report_error.is_empty()
    }

    pub fn can_moderate(&self) -> bool {
        self.moderate_error.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumsList {
    pub list_code: i32,
    pub total_amount: i32,
    pub start_index: i32,
    pub forums: Vec<ForumSummary>,
}

impl ForumsList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (list_code, total_amount, start_index, amount) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let forums = (0..amount.max(0)).map(|_| ForumSummary::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { list_code, total_amount, start_index, forums })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.list_code).int(self.total_amount).int(self.start_index).int(self.forums.len() as i32);
        for forum in &self.forums {
            forum.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumThread {
    pub thread_id: i32,
    pub author_id: i32,
    pub author_name: String,
    pub header: String,
    pub sticky: bool,
    pub locked: bool,
    pub created_seconds_ago: i32,
    pub messages: i32,
    pub unread_messages: i32,
    pub last_message_id: i32,
    pub last_message_author_id: i32,
    pub last_message_author_name: String,
    pub last_message_seconds_ago: i32,
    pub state: i8,
    pub admin_id: i32,
    pub admin_name: String,
    pub admin_operation_seconds_ago: i32,
}

impl ForumThread {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            thread_id: r.int()?,
            author_id: r.int()?,
            author_name: r.string()?,
            header: r.string()?,
            sticky: r.bool()?,
            locked: r.bool()?,
            created_seconds_ago: r.int()?,
            messages: r.int()?,
            unread_messages: r.int()?,
            last_message_id: r.int()?,
            last_message_author_id: r.int()?,
            last_message_author_name: r.string()?,
            last_message_seconds_ago: r.int()?,
            state: r.byte()?,
            admin_id: r.int()?,
            admin_name: r.string()?,
            admin_operation_seconds_ago: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.thread_id).int(self.author_id).str(&self.author_name).str(&self.header).bool(self.sticky).bool(self.locked);
        w.int(self.created_seconds_ago).int(self.messages).int(self.unread_messages).int(self.last_message_id);
        w.int(self.last_message_author_id).str(&self.last_message_author_name).int(self.last_message_seconds_ago);
        w.byte(self.state).int(self.admin_id).str(&self.admin_name).int(self.admin_operation_seconds_ago);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumMessage {
    pub message_id: i32,
    pub message_index: i32,
    pub author_id: i32,
    pub author_name: String,
    pub author_figure: String,
    pub created_seconds_ago: i32,
    pub text: String,
    pub state: i8,
    pub admin_id: i32,
    pub admin_name: String,
    pub admin_operation_seconds_ago: i32,
    pub author_post_count: i32,
}

impl ForumMessage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            message_id: r.int()?,
            message_index: r.int()?,
            author_id: r.int()?,
            author_name: r.string()?,
            author_figure: r.string()?,
            created_seconds_ago: r.int()?,
            text: r.string()?,
            state: r.byte()?,
            admin_id: r.int()?,
            admin_name: r.string()?,
            admin_operation_seconds_ago: r.int()?,
            author_post_count: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.message_id).int(self.message_index).int(self.author_id).str(&self.author_name).str(&self.author_figure);
        w.int(self.created_seconds_ago).str(&self.text).byte(self.state).int(self.admin_id).str(&self.admin_name);
        w.int(self.admin_operation_seconds_ago).int(self.author_post_count);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumThreads {
    pub group_id: i32,
    pub start_index: i32,
    pub threads: Vec<ForumThread>,
}

impl ForumThreads {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (group_id, start_index, amount) = (r.int()?, r.int()?, r.int()?);
        let threads = (0..amount.max(0)).map(|_| ForumThread::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { group_id, start_index, threads })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.start_index).int(self.threads.len() as i32);
        for thread in &self.threads {
            thread.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadMessages {
    pub group_id: i32,
    pub thread_id: i32,
    pub start_index: i32,
    pub messages: Vec<ForumMessage>,
}

impl ThreadMessages {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (group_id, thread_id, start_index, amount) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let messages = (0..amount.max(0)).map(|_| ForumMessage::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { group_id, thread_id, start_index, messages })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id).int(self.start_index).int(self.messages.len() as i32);
        for message in &self.messages {
            message.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumThreadUpdate {
    pub group_id: i32,
    pub thread: ForumThread,
}

impl ForumThreadUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, thread: ForumThread::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id);
        self.thread.write(w);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumMessageUpdate {
    pub group_id: i32,
    pub thread_id: i32,
    pub message: ForumMessage,
}

impl ForumMessageUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, thread_id: r.int()?, message: ForumMessage::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id);
        self.message.write(w);
    }
}

macro_rules! int_composer {
    ($name:ident { $($field:ident),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: i32,)+
        }

        impl Outgoing for $name {
            const NAME: &'static str = stringify!($name);
            fn write(&self, w: &mut Writer) {
                $(w.int(self.$field);)+
            }
        }
    };
}

int_composer!(GetForumStats { group_id });
int_composer!(GetForumsList { list_code, start_index, amount });
int_composer!(GetThreads { group_id, start_index, amount });
int_composer!(GetMessages { group_id, thread_id, start_index, amount });
int_composer!(GetThread { group_id, thread_id });
int_composer!(ModerateThread { group_id, thread_id, state });
int_composer!(ModerateMessage { group_id, thread_id, message_id, state });
int_composer!(UpdateForumSettings { group_id, read, post_messages, post_threads, moderate });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetUnreadForumsCount;

impl Outgoing for GetUnreadForumsCount {
    const NAME: &'static str = "GetUnreadForumsCount";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostForumMessage {
    pub group_id: i32,
    pub thread_id: i32,
    pub subject: String,
    pub message: String,
}

impl Outgoing for PostForumMessage {
    const NAME: &'static str = "PostMessage";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id).str(&self.subject).str(&self.message);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateThread {
    pub group_id: i32,
    pub thread_id: i32,
    pub sticky: bool,
    pub locked: bool,
}

impl Outgoing for UpdateThread {
    const NAME: &'static str = "UpdateThread";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.thread_id).bool(self.sticky).bool(self.locked);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadMarker {
    pub group_id: i32,
    pub last_message_id: i32,
    pub all_read: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateForumReadMarker(pub Vec<ReadMarker>);

impl Outgoing for UpdateForumReadMarker {
    const NAME: &'static str = "UpdateForumReadMarker";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for marker in &self.0 {
            w.int(marker.group_id).int(marker.last_message_id).bool(marker.all_read);
        }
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

    fn summary() -> ForumSummary {
        ForumSummary {
            group_id: 4,
            name: "Forum".into(),
            total_threads: 2,
            total_messages: 9,
            unread_messages: 3,
            last_message_author_name: "Someone".into(),
            ..ForumSummary::default()
        }
    }

    fn thread() -> ForumThread {
        ForumThread { thread_id: 5, header: "Hello".into(), sticky: true, messages: 4, state: 10, ..ForumThread::default() }
    }

    #[test]
    fn forum_payloads_round_trip() {
        let list = ForumsList { list_code: 2, total_amount: 1, start_index: 0, forums: vec![summary()] };
        assert_eq!(ForumsList::parse(&mut Reader::new(&body(|w| list.write(w)))).unwrap(), list);
        let data = ForumData { summary: summary(), read_error: "not_member".into(), is_staff: true, ..ForumData::default() };
        let parsed = ForumData::parse(&mut Reader::new(&body(|w| data.write(w)))).unwrap();
        assert_eq!(parsed, data);
        assert!(!parsed.can_read() && parsed.can_post_thread());
        let threads = ForumThreads { group_id: 4, start_index: 0, threads: vec![thread()] };
        assert_eq!(ForumThreads::parse(&mut Reader::new(&body(|w| threads.write(w)))).unwrap(), threads);
        let message = ForumMessage { message_id: 8, text: "Hi".into(), state: 20, ..ForumMessage::default() };
        let messages = ThreadMessages { group_id: 4, thread_id: 5, start_index: 0, messages: vec![message.clone()] };
        assert_eq!(ThreadMessages::parse(&mut Reader::new(&body(|w| messages.write(w)))).unwrap(), messages);
        let update = ForumMessageUpdate { group_id: 4, thread_id: 5, message };
        assert_eq!(ForumMessageUpdate::parse(&mut Reader::new(&body(|w| update.write(w)))).unwrap(), update);
        assert_eq!(ForumMessageState::from_wire(10), ForumMessageState::HiddenByAdmin);
    }

    #[test]
    fn read_markers_and_unread_counts() {
        let mut forum = summary();
        assert_eq!(forum.last_read_message_id(), 6);
        forum.set_last_read_message_id(20);
        assert_eq!(forum.unread_messages, 0);
        forum.add_new_thread(&thread());
        assert_eq!((forum.total_threads, forum.total_messages), (3, 10));
        let markers = UpdateForumReadMarker(vec![ReadMarker { group_id: 4, last_message_id: 9, all_read: true }]);
        let bytes = body(|w| markers.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.int().unwrap(), r.bool().unwrap()), (1, 4, 9, true));
        let update = UpdateThread { group_id: 4, thread_id: 5, sticky: true, locked: false };
        let bytes = body(|w| update.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.bool().unwrap(), r.bool().unwrap()), (4, 5, true, false));
    }
}
