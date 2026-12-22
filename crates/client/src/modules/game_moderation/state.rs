use proto::messages::{CfhCategory, ClassifiedUser, Issue, ModeratorInit, ModeratorPermissions, ModeratorToolPreferences};

use super::reveal::BadgeCodes;

#[derive(Debug, Default)]
pub struct ModerationState {
    pub permissions: ModeratorPermissions,
    pub message_templates: Vec<String>,
    pub room_message_templates: Vec<String>,
    pub topics: Vec<i32>,
    pub preferences: ModeratorToolPreferences,
    pub arriving: Vec<Issue>,
    pub classified: Vec<ClassifiedUser>,
    pub badge_codes: BadgeCodes,
}

impl ModerationState {
    pub fn begin(&mut self, init: ModeratorInit) {
        self.permissions = init.permissions;
        self.message_templates = init.message_templates;
        self.room_message_templates = init.room_message_templates;
        self.arriving = init.issues;
    }

    pub fn set_topics(&mut self, categories: &[CfhCategory]) {
        self.topics = categories.iter().flat_map(|category| category.topics.iter().map(|topic| topic.id)).collect();
    }
}
