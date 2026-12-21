use proto::messages::{
    CallForHelp, CallForHelpFromForumMessage, CallForHelpFromForumThread, CallForHelpFromIM, CallForHelpFromPhoto, CfhCategory, CfhTopic, ChatReviewSessionCreate,
    ReportedChat,
};

use super::flow::ReportKind;
use super::registry::{ChatRegistry, MessageRegistry, UserRegistry};
use super::view::UserRow;

pub const UNLAWFUL_CATEGORIES: [&str; 1] = ["unlawful_activity"];
pub const ROOM_REPORT_TOPIC: &str = "inappropiate_room_group_event";
pub const ROOM_REPORT_TOPIC_ID: i32 = 34;
pub const ROOM_REPORT_CATEGORY: &str = "room_report";
const TOPICS_WITHOUT_IGNORE: [i32; 1] = [21];
const BULLYING_TOPIC: &str = "bullying";
pub const MIN_MESSAGE: usize = 15;
pub const MAX_MESSAGE: usize = 253;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ForumPost {
    pub group_id: i32,
    pub thread_id: i32,
    pub message_id: i32,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub kind: ReportKind,
    pub user_id: i32,
    pub user_name: String,
    pub room_id: i32,
    pub room_name: String,
    pub forum: ForumPost,
    pub topic: Option<CfhTopic>,
    pub category: String,
    pub message: String,
    pub photo: ReportedPhoto,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportedPhoto {
    pub extra_data_id: String,
    pub room_object_id: i32,
}

impl Default for Report {
    fn default() -> Self {
        Self {
            kind: ReportKind::Default,
            user_id: -1,
            user_name: String::new(),
            room_id: -1,
            room_name: String::new(),
            forum: ForumPost::default(),
            topic: None,
            category: String::new(),
            message: String::new(),
            photo: ReportedPhoto::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submission {
    Call(CallForHelp),
    InstantMessages(CallForHelpFromIM),
    ChatReview(ChatReviewSessionCreate),
    Photo(CallForHelpFromPhoto),
    ForumThread(CallForHelpFromForumThread),
    ForumMessage(CallForHelpFromForumMessage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageError {
    Unlawful,
    Missing,
    TooShort,
}

impl MessageError {
    pub fn text(self) -> &'static str {
        match self {
            Self::Unlawful => "${help.emergency.main.step.one.description}",
            Self::Missing => "${help.cfh.error.nomsg}",
            Self::TooShort => "${help.cfh.error.msgtooshort}",
        }
    }
}

pub struct Unlawful<'a> {
    pub confirmed: bool,
    pub name: &'a str,
    pub email: &'a str,
}

impl Report {
    pub fn unlawful(&self) -> bool {
        UNLAWFUL_CATEGORIES.contains(&self.category.as_str())
    }

    pub fn check_message(&self, message: &str, unlawful: Unlawful, minimum: usize) -> Result<(), MessageError> {
        if self.unlawful() && (!unlawful.confirmed || unlawful.name.is_empty() || unlawful.email.is_empty()) {
            return Err(MessageError::Unlawful);
        }
        match message.chars().count() {
            0 => Err(MessageError::Missing),
            n if n < minimum => Err(MessageError::TooShort),
            _ => Ok(()),
        }
    }

    pub fn users(&mut self, users: &UserRegistry, chats: &ChatRegistry, room_caption: impl Fn(&str) -> String) -> Vec<UserRow> {
        let mut rows = Vec::new();
        let mut at = 0;
        let mut found = false;
        for user in users.users() {
            if chats.by_user(user.user_id).next().is_none() {
                continue;
            }
            let selected = user.user_id == self.user_id;
            let room = if user.room_name.is_empty() { String::new() } else { room_caption(&user.room_name) };
            rows.insert(at, UserRow { user_id: user.user_id, name: user.name.clone(), room, selected });
            if selected {
                self.room_id = user.room_id;
                at = 1;
                found = true;
            }
        }
        if !found {
            self.user_id = -1;
            self.room_id = -1;
        }
        rows
    }

    pub fn chat_rows(&self, chats: &ChatRegistry, own_id: i32) -> Vec<(u32, String, bool)> {
        chats
            .items()
            .iter()
            .filter(|c| self.user_id <= 0 || c.user_id == self.user_id)
            .filter(|c| c.user_id != own_id)
            .map(|c| (c.index, c.text.clone(), c.selected))
            .collect()
    }

    pub fn message_rows(&self, ims: &MessageRegistry) -> Vec<(u32, String, bool)> {
        ims.by_user(self.user_id).iter().map(|m| (m.index, m.text.clone(), m.selected)).collect()
    }

    pub fn toggle_message(&self, ims: &mut MessageRegistry, index: u32) -> Option<bool> {
        let item = ims.get_mut(self.user_id, index)?;
        item.selected = !item.selected;
        Some(item.selected)
    }

    pub fn has_selection(&self, chats: &ChatRegistry, ims: &MessageRegistry) -> bool {
        match self.kind {
            ReportKind::InstantMessage => ims.by_user(self.user_id).iter().any(|m| m.selected),
            _ => chats.selected().next().is_some(),
        }
    }

    pub fn toggle_chat(&mut self, chats: &mut ChatRegistry, index: u32) -> Option<bool> {
        let item = chats.get_mut(index)?;
        if !item.selected && item.room_id != self.room_id {
            self.room_id = item.room_id;
        }
        item.selected = !item.selected;
        Some(item.selected)
    }

    pub fn ignores_reported_user(&self) -> Option<i32> {
        let topic = self.topic.as_ref()?;
        (self.user_id > 0 && !TOPICS_WITHOUT_IGNORE.contains(&topic.id)).then_some(self.user_id)
    }

    pub fn submission(&self, chats: &ChatRegistry, ims: &MessageRegistry, contact: (&str, &str), chat_review: bool) -> Option<Submission> {
        let topic = self.topic.as_ref().filter(|_| !self.message.is_empty())?;
        let (name, email) = if self.unlawful() { (contact.0.to_string(), contact.1.to_string()) } else { (String::new(), String::new()) };
        let message = self.message.clone();
        Some(match self.kind {
            ReportKind::InstantMessage => Submission::InstantMessages(CallForHelpFromIM {
                message,
                topic_id: topic.id,
                reported_user_id: self.user_id,
                chats: ims
                    .by_user(self.user_id)
                    .iter()
                    .filter(|m| m.selected)
                    .map(|m| ReportedChat { user_id: m.reported_sender(), text: m.text.clone() })
                    .collect(),
                name,
                email,
            }),
            ReportKind::Photo => Submission::Photo(CallForHelpFromPhoto {
                extra_data_id: self.photo.extra_data_id.clone(),
                room_id: self.room_id,
                reported_user_id: self.user_id,
                topic_id: topic.id,
                room_object_id: self.photo.room_object_id,
                reporter_name: name,
                reporter_email: email,
            }),
            ReportKind::ForumThread => {
                let ForumPost { group_id, thread_id, .. } = self.forum;
                Submission::ForumThread(CallForHelpFromForumThread { group_id, thread_id, topic_id: topic.id, message, name, email })
            }
            ReportKind::ForumMessage => {
                let ForumPost { group_id, thread_id, message_id } = self.forum;
                let topic_id = topic.id;
                Submission::ForumMessage(CallForHelpFromForumMessage { group_id, thread_id, message_id, topic_id, message, name, email })
            }
            ReportKind::Room => Submission::Call(CallForHelp {
                message,
                topic_id: topic.id,
                reported_user_id: -1,
                room_id: self.room_id,
                chats: Vec::new(),
                name,
                email,
            }),
            ReportKind::Default if chat_review && topic.name == BULLYING_TOPIC => {
                Submission::ChatReview(ChatReviewSessionCreate { reported_user_id: self.user_id, room_id: self.room_id })
            }
            ReportKind::Default => Submission::Call(CallForHelp {
                message,
                topic_id: topic.id,
                reported_user_id: self.user_id,
                room_id: self.room_id,
                chats: chats.selected().map(|c| ReportedChat { user_id: c.user_id, text: c.text.clone() }).collect(),
                name,
                email,
            }),
        })
    }
}

pub fn topic_named<'a>(categories: &'a [CfhCategory], name: &str) -> Option<&'a CfhTopic> {
    categories.iter().flat_map(|c| &c.topics).find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_help::registry::ChatLine;
    use std::time::Duration;

    fn registries() -> (UserRegistry, ChatRegistry) {
        let mut users = UserRegistry::default();
        users.register_room(3, "Lobby");
        for (id, name) in [(10, "Ada"), (11, "Bo"), (12, "Cy"), (13, "Di")] {
            users.register_user(id, name, "hd-1");
        }
        let mut chats = ChatRegistry::default();
        for (id, text) in [(10, "a"), (11, "b"), (12, "c"), (13, "d"), (11, "e")] {
            chats.add(ChatLine { room_id: 3, room_name: "Lobby", user_id: id, user_name: "x", text }, Duration::ZERO);
        }
        (users, chats)
    }

    #[test]
    fn the_reported_user_leads_the_list_in_reference_order() {
        let (users, chats) = registries();
        let mut report = Report { user_id: 12, ..Report::default() };
        let rows = report.users(&users, &chats, |r| format!("in {r}"));
        assert_eq!(rows.iter().map(|r| r.user_id).collect::<Vec<_>>(), vec![12, 13, 11, 10]);
        assert_eq!((report.room_id, rows[0].selected, rows[0].room.as_str()), (3, true, "in Lobby"));
        let mut nobody = Report { user_id: 99, ..Report::default() };
        assert_eq!(nobody.users(&users, &chats, |r| r.to_string()).len(), 4);
        assert_eq!((nobody.user_id, nobody.room_id), (-1, -1));
    }

    #[test]
    fn a_call_carries_the_selected_chat_lines() {
        let (_, mut chats) = registries();
        let mut report = Report { user_id: 11, room_id: 3, message: "long enough message here".into(), ..Report::default() };
        assert_eq!(report.chat_rows(&chats, 1).iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), vec!["b", "e"]);
        let index = chats.by_user(11).last().map(|c| c.index).unwrap();
        assert_eq!(report.toggle_chat(&mut chats, index), Some(true));
        report.topic = Some(CfhTopic { name: "bullying".into(), id: 6, consequence: String::new() });
        let Some(Submission::Call(call)) = report.submission(&chats, &MessageRegistry::default(), ("n", "e"), false) else { panic!() };
        assert_eq!((call.reported_user_id, call.topic_id, call.chats.len(), call.name.as_str()), (11, 6, 1, ""));
        assert_eq!(report.ignores_reported_user(), Some(11));
        let review = report.submission(&chats, &MessageRegistry::default(), ("n", "e"), true);
        assert_eq!(review, Some(Submission::ChatReview(ChatReviewSessionCreate { reported_user_id: 11, room_id: 3 })));
    }

    #[test]
    fn instant_message_reports_carry_the_selected_messages() {
        let mut ims = MessageRegistry::default();
        ims.add(8, "Ada", "first", Duration::ZERO);
        ims.add(8, "Ada", "second", Duration::ZERO);
        let report = Report {
            kind: ReportKind::InstantMessage,
            user_id: 8,
            message: "long enough message here".into(),
            topic: Some(CfhTopic { name: "bullying".into(), id: 6, consequence: String::new() }),
            ..Report::default()
        };
        assert!(!report.has_selection(&ChatRegistry::default(), &ims));
        let index = report.message_rows(&ims)[1].0;
        assert_eq!(report.toggle_message(&mut ims, index), Some(true));
        assert!(report.has_selection(&ChatRegistry::default(), &ims));
        let Some(Submission::InstantMessages(call)) = report.submission(&ChatRegistry::default(), &ims, ("", ""), true) else { panic!() };
        assert_eq!((call.reported_user_id, call.chats), (8, vec![ReportedChat { user_id: 8, text: "second".into() }]));
        let empty = Report { message: String::new(), ..report };
        assert_eq!(empty.submission(&ChatRegistry::default(), &ims, ("", ""), false), None);
    }

    #[test]
    fn messages_must_be_long_enough() {
        let report = Report::default();
        let ok = || Unlawful { confirmed: false, name: "", email: "" };
        assert_eq!(report.check_message("", ok(), MIN_MESSAGE), Err(MessageError::Missing));
        assert_eq!(report.check_message("short", ok(), MIN_MESSAGE), Err(MessageError::TooShort));
        assert_eq!(report.check_message("this one is long enough", ok(), MIN_MESSAGE), Ok(()));
        let unlawful = Report { category: "unlawful_activity".into(), ..Report::default() };
        assert_eq!(unlawful.check_message("this one is long enough", ok(), MIN_MESSAGE), Err(MessageError::Unlawful));
    }
}
