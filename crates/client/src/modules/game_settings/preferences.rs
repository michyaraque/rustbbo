use proto::messages::{AccountPreferences, ChatPreferences, OnlineIndicator, WiredPreferences};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiFlag {
    FriendBarOpen = 1,
    RoomToolsOpen = 2,
    WiredWarningIgnored = 4,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    ui_flags: i32,
    pub chat: ChatPreferences,
    pub room_invites_ignored: bool,
    pub camera_follow_disabled: bool,
    pub online_indicator: OnlineIndicator,
    pub wired: WiredPreferences,
    pub keyboard_layout: i32,
}

impl Preferences {
    pub fn apply(&mut self, p: &AccountPreferences) {
        self.ui_flags = p.ui_flags;
        self.chat = p.chat;
        self.room_invites_ignored = p.room_invites_ignored;
        self.camera_follow_disabled = p.room_camera_follow_disabled;
        self.online_indicator = p.online_indicator;
        self.wired = p.wired.clone();
        self.keyboard_layout = p.keyboard_layout;
    }

    pub fn has_flag(&self, flag: UiFlag) -> bool {
        self.ui_flags & flag as i32 != 0
    }

    pub fn set_flag(&mut self, flag: UiFlag, on: bool) -> Option<i32> {
        if self.has_flag(flag) == on {
            return None;
        }
        self.ui_flags ^= flag as i32;
        Some(self.ui_flags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_flags_change_one_bit_and_report_only_changes() {
        let mut p = Preferences { ui_flags: 3, ..Preferences::default() };
        assert_eq!(p.set_flag(UiFlag::WiredWarningIgnored, false), None);
        assert_eq!(p.set_flag(UiFlag::WiredWarningIgnored, true), Some(7));
        assert!(p.has_flag(UiFlag::WiredWarningIgnored));
        assert_eq!(p.set_flag(UiFlag::WiredWarningIgnored, true), None);
        assert_eq!(p.set_flag(UiFlag::WiredWarningIgnored, false), Some(3));
    }
}
