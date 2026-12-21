use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::config::Config;
use super::preferences::{Preferences, UiFlag};
use crate::windows::dropdown::{self, Menus};

pub const ONLINE_INDICATOR: &str = "online_indicator_preference";
pub const KEYBOARD_LAYOUT: &str = "keyboard_layout";
const OPTIONS: &str = "other_settings_options";
const BACK: &str = "back_btn";
const LAYOUT_GAP: i32 = 12;
const WIRED_WARNING_ROW: &str = "ignore_wired_ui_warning";
const WIRED_WARNING_ENABLED: &str = "wired.ui.safety.ignore.enabled";
const CAMERA_ROW: &str = "disable_room_camera_follow";
const RESET_PHONE: &str = "btn_reset_phone_number_collection";
const CAMERA_FOLLOW_ENABLED: &str = "room.camera.follow_user";
const SMS_VERIFICATION: &str = "sms.identity.verification.enabled";
const SMS_BUTTON: &str = "sms.identity.verification.button.enabled";
const PHONE_VERIFICATION: &str = "phone.verification.status";
const PHONE_COLLECTION: &str = "phone.collection.status";
const VERIFIED: i32 = 2;
const NON_EXISTING: i32 = 0;
const NEVER_AGAIN: i32 = 2;

const INDICATORS: [(&str, &str); 3] = [
    ("memenu.settings.other.friend.online.notification.0", "Everyone"),
    ("memenu.settings.other.friend.online.notification.1", "Users in my relationship status"),
    ("memenu.settings.other.friend.online.notification.2", "Nobody"),
];

const KEYBOARD_LAYOUTS: [&str; 3] = ["qwerty", "azerty", "qwertz"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    IgnoreRoomInvites,
    DisableWiredWhisper,
    CollapseAvatarActions,
    DisableCameraFollow,
    IgnoreWiredWarning,
}

impl Toggle {
    const ALL: [Toggle; 5] = [
        Self::IgnoreRoomInvites,
        Self::DisableWiredWhisper,
        Self::CollapseAvatarActions,
        Self::DisableCameraFollow,
        Self::IgnoreWiredWarning,
    ];

    fn checkbox(self) -> &'static str {
        match self {
            Self::IgnoreRoomInvites => "ignore_room_invites_checkbox",
            Self::DisableWiredWhisper => "disable_wired_whisper_checkbox",
            Self::CollapseAvatarActions => "collapse_avatar_actions_checkbox",
            Self::DisableCameraFollow => "disable_room_camera_follow_checkbox",
            Self::IgnoreWiredWarning => "ignore_wired_ui_warning_checkbox",
        }
    }

    fn get(self, p: &Preferences) -> bool {
        match self {
            Self::IgnoreRoomInvites => p.room_invites_ignored,
            Self::DisableWiredWhisper => p.wired.whisper_disabled,
            Self::CollapseAvatarActions => p.avatar_actions_collapsed,
            Self::DisableCameraFollow => p.camera_follow_disabled,
            Self::IgnoreWiredWarning => p.has_flag(UiFlag::WiredWarningIgnored),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherClick {
    Back,
    Toggle(Toggle, bool),
    ConfirmWarningOptOut,
    ResetPhoneNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lock {
    #[default]
    Free,
    Cinematic,
}

pub struct OtherView {
    camera: Lock,
    pub window: Window,
}

impl Menus for OtherView {
    const MENUS: &'static [&'static str] = &[ONLINE_INDICATOR, KEYBOARD_LAYOUT];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

pub fn reset_phone_visible(config: &Config) -> bool {
    let verified = config.integer(PHONE_VERIFICATION, NON_EXISTING) == VERIFIED;
    let collection = config.integer(PHONE_COLLECTION, NON_EXISTING);
    config.flag(SMS_VERIFICATION) && !verified && (collection == NEVER_AGAIN || (config.flag(SMS_BUTTON) && collection == NON_EXISTING))
}

impl OtherView {
    pub fn new(template: &Node, config: &Config, preferences: &Preferences) -> Self {
        let mut window = Window::new(template.clone());
        for toggle in [Toggle::IgnoreRoomInvites, Toggle::DisableWiredWhisper, Toggle::CollapseAvatarActions, Toggle::IgnoreWiredWarning] {
            window.select(toggle.checkbox(), toggle.get(preferences));
        }
        window.caption("collapse_avatar_actions_label", config.text("memenu.settings.other.avatar.clickthrough", "Click through avatars"));
        let items = INDICATORS.iter().map(|&(key, fallback)| config.text(key, fallback)).collect();
        dropdown::populate(&mut window, ONLINE_INDICATOR, items, preferences.online_indicator.wire());
        let layouts = KEYBOARD_LAYOUTS
            .iter()
            .map(|name| config.text(&format!("memenu.settings.other.keyboard_layout.{name}"), &name.to_uppercase()))
            .collect();
        dropdown::populate(&mut window, KEYBOARD_LAYOUT, layouts, preferences.keyboard_layout);
        window.show(WIRED_WARNING_ROW, config.flag_unless_unset(WIRED_WARNING_ENABLED));
        let camera = config.flag(CAMERA_FOLLOW_ENABLED);
        window.show(CAMERA_ROW, camera);
        if camera {
            window.select(Toggle::DisableCameraFollow.checkbox(), preferences.camera_follow_disabled);
        }
        window.show(RESET_PHONE, reset_phone_visible(config));
        let mut view = Self { window, camera: Lock::default() };
        view.update_settings_layout();
        view
    }

    pub fn lock_camera(&mut self, locked: Lock) {
        if self.camera != locked
            && let Some(row) = self.window.node_mut(CAMERA_ROW)
        {
            crate::windows::disable_choices(row, locked == Lock::Cinematic);
            self.camera = locked;
        }
    }

    pub fn update_settings_layout(&mut self) {
        self.window.arrange();
        let (Some(options), Some(back)) = (self.window.root.find(OPTIONS).map(|n| n.rect), self.window.root.find(BACK).map(|n| n.rect))
        else {
            return;
        };
        let top = options.y + options.h + LAYOUT_GAP;
        let width = self.window.root.rect.w;
        self.window.root.resize(width, top + back.h + LAYOUT_GAP);
        if let Some(back) = self.window.node_mut(BACK) {
            back.rect.y = top;
        }
    }

    pub fn warning_ignored(&mut self) {
        self.window.select(Toggle::IgnoreWiredWarning.checkbox(), true);
    }

    pub fn click(&mut self, path: &[String]) -> Option<OtherClick> {
        let last = path.last()?.as_str();
        if last == BACK {
            return Some(OtherClick::Back);
        }
        if last == RESET_PHONE {
            self.window.show(RESET_PHONE, false);
            self.update_settings_layout();
            return Some(OtherClick::ResetPhoneNumber);
        }
        let toggle = Toggle::ALL.into_iter().find(|t| t.checkbox() == last)?;
        let selected = self.window.root.find(last).is_some_and(|n| n.state == State::Selected);
        if toggle == Toggle::IgnoreWiredWarning && !selected {
            return Some(OtherClick::ConfirmWarningOptOut);
        }
        self.window.select(last, !selected);
        Some(OtherClick::Toggle(toggle, !selected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::gamedata::Variables;

    #[test]
    fn reset_phone_button_follows_the_verification_variables() {
        let texts = Variables::default();
        let visible = |vars: &str| reset_phone_visible(&Config::new(&texts, &Variables::parse(vars)));
        assert!(!visible(""));
        assert!(visible("sms.identity.verification.enabled=true\nphone.collection.status=2"));
        assert!(!visible("sms.identity.verification.enabled=true\nphone.collection.status=0"));
        assert!(visible("sms.identity.verification.enabled=1\nsms.identity.verification.button.enabled=true"));
        assert!(!visible("sms.identity.verification.enabled=true\nphone.collection.status=2\nphone.verification.status=2"));
    }
}
