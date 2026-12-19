use proto::messages::{AccountPreferences, ChatPreferences, OnlineIndicator, WiredPreferences};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    pub chat: ChatPreferences,
    pub room_invites_ignored: bool,
    pub camera_follow_disabled: bool,
    pub online_indicator: OnlineIndicator,
    pub wired: WiredPreferences,
    pub keyboard_layout: i32,
    pub avatar_actions_collapsed: bool,
}

impl Preferences {
    pub fn apply(&mut self, p: &AccountPreferences) {
        self.chat = p.chat;
        self.room_invites_ignored = p.room_invites_ignored;
        self.camera_follow_disabled = p.room_camera_follow_disabled;
        self.online_indicator = p.online_indicator;
        self.wired = p.wired.clone();
        self.keyboard_layout = p.keyboard_layout;
    }
}
