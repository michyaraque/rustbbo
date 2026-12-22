use proto::messages::BanDuration;

use super::info::AvatarInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Actions,
    Moderate,
    Ban,
    Mute,
    Relationship,
    Ambassador,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    pub report: bool,
    pub account_safety_locked: bool,
    pub citizenship: bool,
    pub pass_hand_item: bool,
    pub relationships: bool,
    pub ambassador: bool,
    pub wired_inspect: bool,
}

pub fn buttons(mode: Mode, info: &AvatarInfo, flags: Flags) -> Vec<&'static str> {
    let blocked = info.is_blocked;
    let mut out = Vec::new();
    let mut show = |name: &'static str, visible: bool| {
        if visible {
            out.push(name);
        }
    };
    match mode {
        Mode::Actions => {
            show("open_profile", blocked);
            show("moderate", info.moderate_has_content());
            show("friend", info.can_be_asked_as_friend && !blocked);
            show("ignore", !info.is_ignored && !blocked);
            show("unignore", info.is_ignored && !blocked);
            show("report", flags.report && !blocked);
            show("respect", info.respect_left > 0 && !blocked);
            show("replenish_respect", info.respect_left <= 0 && info.respect_replenishes_left > 0 && !blocked);
            show("trade", flags.citizenship || (!flags.account_safety_locked && info.can_trade && !blocked));
            show("whisper", !blocked);
            show("pass_handitem", flags.pass_hand_item);
            show("relationship", flags.relationships && info.is_friend && !blocked);
            show("ambassador", flags.ambassador);
            show("wired_inspect", flags.wired_inspect);
        }
        Mode::Moderate => {
            show("invite_to_group", info.can_be_invited);
            show("kick", info.can_be_kicked);
            show("ban_with_duration", info.can_be_banned);
            show("mute", info.can_be_muted);
            show("give_rights", info.show_give_rights());
            show("remove_rights", info.show_remove_rights());
            show("actions", true);
        }
        Mode::Ban => out.extend(["ban_hour", "ban_day", "perm_ban", "actions"]),
        Mode::Mute => out.extend(["mute_2min", "mute_5min", "mute_10min", "actions"]),
        Mode::Relationship => out.extend(["relationship_grid", "no_relationship", "actions"]),
        Mode::Ambassador => out.extend([
            "ambassador_kick",
            "ambassador_alert",
            "ambassador_mute_15min",
            "ambassador_mute_60min",
            "ambassador_mute_18hour",
            "ambassador_mute_36hour",
            "ambassador_mute_72hour",
            "ambassador_unmute",
            "actions",
        ]),
    }
    out
}

pub const RELATIONSHIP_NONE: i32 = 0;
pub const RELATIONSHIP_HEART: i32 = 1;
pub const RELATIONSHIP_SMILE: i32 = 2;
pub const RELATIONSHIP_BOBBA: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Switch(Mode),
    Whisper,
    Friend,
    InviteToGroup,
    Respect,
    ReplenishRespect,
    WiredInspect,
    OpenProfile,
    Ignore,
    Unignore,
    Kick,
    Ban(BanDuration),
    Mute(i32),
    GiveRights,
    RemoveRights,
    Trade,
    Report,
    PassHandItem,
    Relationship(i32),
    AmbassadorAlert,
    AmbassadorKick,
    AmbassadorMute(i32),
    AmbassadorUnmute,
}

pub fn action(button: &str) -> Option<Action> {
    Some(match button {
        "whisper" => Action::Whisper,
        "friend" => Action::Friend,
        "invite_to_group" => Action::InviteToGroup,
        "respect" => Action::Respect,
        "replenish_respect" => Action::ReplenishRespect,
        "wired_inspect" => Action::WiredInspect,
        "open_profile" => Action::OpenProfile,
        "ignore" => Action::Ignore,
        "unignore" => Action::Unignore,
        "kick" => Action::Kick,
        "ban_hour" => Action::Ban(BanDuration::Hour),
        "ban_day" => Action::Ban(BanDuration::Day),
        "perm_ban" => Action::Ban(BanDuration::Permanent),
        "mute_2min" => Action::Mute(2),
        "mute_5min" => Action::Mute(5),
        "mute_10min" => Action::Mute(10),
        "ban_with_duration" => Action::Switch(Mode::Ban),
        "mute" => Action::Switch(Mode::Mute),
        "give_rights" => Action::GiveRights,
        "remove_rights" => Action::RemoveRights,
        "trade" => Action::Trade,
        "moderate" => Action::Switch(Mode::Moderate),
        "report" => Action::Report,
        "actions" => Action::Switch(Mode::Actions),
        "relationship" => Action::Switch(Mode::Relationship),
        "pass_handitem" => Action::PassHandItem,
        "relationship_heart" => Action::Relationship(RELATIONSHIP_HEART),
        "relationship_smile" => Action::Relationship(RELATIONSHIP_SMILE),
        "relationship_bobba" => Action::Relationship(RELATIONSHIP_BOBBA),
        "no_relationship" => Action::Relationship(RELATIONSHIP_NONE),
        "ambassador" => Action::Switch(Mode::Ambassador),
        "ambassador_alert" => Action::AmbassadorAlert,
        "ambassador_kick" => Action::AmbassadorKick,
        "ambassador_mute_2min" => Action::AmbassadorMute(2),
        "ambassador_mute_10min" => Action::AmbassadorMute(10),
        "ambassador_mute_15min" => Action::AmbassadorMute(15),
        "ambassador_mute_60min" => Action::AmbassadorMute(60),
        "ambassador_mute_18hour" => Action::AmbassadorMute(1080),
        "ambassador_mute_36hour" => Action::AmbassadorMute(2160),
        "ambassador_mute_72hour" => Action::AmbassadorMute(4320),
        "ambassador_unmute" => Action::AmbassadorUnmute,
        _ => return None,
    })
}

impl Action {
    pub fn closes(self, respect_left_after: i32) -> bool {
        match self {
            Action::Switch(_) => false,
            Action::Respect => respect_left_after <= 0,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_mode_shows_buttons_by_the_reference_rules() {
        let info = AvatarInfo { can_be_asked_as_friend: true, respect_left: 2, can_trade: true, ..AvatarInfo::default() };
        let shown = buttons(Mode::Actions, &info, Flags { report: true, ..Flags::default() });
        assert_eq!(shown, vec!["friend", "ignore", "report", "respect", "trade", "whisper"]);
        let spent = AvatarInfo { respect_left: 0, respect_replenishes_left: 1, is_ignored: true, ..AvatarInfo::default() };
        let shown = buttons(Mode::Actions, &spent, Flags { account_safety_locked: true, ..Flags::default() });
        assert_eq!(shown, vec!["unignore", "replenish_respect", "whisper"]);
    }

    #[test]
    fn blocked_users_only_offer_the_profile() {
        let info = AvatarInfo { is_blocked: true, respect_left: 3, can_be_asked_as_friend: true, ..AvatarInfo::default() };
        assert_eq!(buttons(Mode::Actions, &info, Flags::default()), vec!["open_profile"]);
    }

    #[test]
    fn moderation_submodes_end_with_the_back_link() {
        let info = AvatarInfo { am_i_owner: true, can_be_kicked: true, ..AvatarInfo::default() };
        assert_eq!(buttons(Mode::Moderate, &info, Flags::default()), vec!["kick", "give_rights", "actions"]);
        assert_eq!(buttons(Mode::Mute, &info, Flags::default()).last(), Some(&"actions"));
    }

    #[test]
    fn buttons_map_to_actions_and_respect_keeps_the_menu_open() {
        assert_eq!(action("perm_ban"), Some(Action::Ban(BanDuration::Permanent)));
        assert_eq!(action("ambassador_mute_18hour"), Some(Action::AmbassadorMute(1080)));
        assert_eq!(action("moderate"), Some(Action::Switch(Mode::Moderate)));
        assert_eq!(action("unknown"), None);
        assert!(!Action::Respect.closes(1) && Action::Respect.closes(0));
        assert!(Action::Kick.closes(0) && !Action::Switch(Mode::Ban).closes(0));
    }
}
