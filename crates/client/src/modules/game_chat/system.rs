use proto::messages::{Chat as ChatMessage, RemainingMutePeriod, RespectNotification, UnitKind};
use proto::wire::Reader;

use crate::modules::game_chat::bubble::ChatKind;
use crate::host::State;

pub const RESPECT_PACKET: &str = "RespectNotification";
pub const RESPECT_KIND: &str = "respect";
pub const MUTE_PACKET: &str = "RemainingMutePeriod";
pub const MUTE_KIND: &str = "mute";
const GENERIC_STYLE: i32 = 1;
const RESPECT_KEY: &str = "widgets.chatbubble.respect";
const MUTE_KEY: &str = "widget.chatbubble.mutetime";

pub fn is_notification(kind: &str) -> bool {
    matches!(kind, RESPECT_KIND | RESPECT_PACKET | MUTE_KIND | MUTE_PACKET)
}

pub fn chat_kind(name: &str) -> ChatKind {
    match name {
        "shout" | "Shout" => ChatKind::Shout,
        "whisper" | "Whisper" => ChatKind::Whisper,
        kind if is_notification(kind) => ChatKind::Notification,
        _ => ChatKind::Speak,
    }
}

pub fn parse(state: &State, name: &str, r: &mut Reader) -> Option<ChatMessage> {
    match name {
        RESPECT_PACKET => respect(state, r),
        MUTE_PACKET => mute_remaining(state, r),
        _ => None,
    }
}

fn text(state: &State, key: &str) -> String {
    state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default()
}

fn respect(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = RespectNotification::parse(r).ok()?;
    let unit = state.units.map.values().find(|u| u.info.kind == UnitKind::User && u.info.web_id == n.user_id)?;
    Some(ChatMessage { index: unit.info.index, text: fill(&text(state, RESPECT_KEY), &unit.info.name), gesture: 0, style: GENERIC_STYLE })
}

fn mute_remaining(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = RemainingMutePeriod::parse(r).ok()?;
    let me = state.me.as_ref()?.id;
    let unit = state.units.map.values().find(|u| u.info.kind == UnitKind::User && u.info.web_id == me)?;
    Some(ChatMessage { index: unit.info.index, text: mute_time(&text(state, MUTE_KEY), n.seconds_remaining), gesture: 0, style: GENERIC_STYLE })
}

fn fill(template: &str, name: &str) -> String {
    template.replace("%username%", name)
}

fn mute_time(template: &str, seconds: i32) -> String {
    let (hours, minutes) = if seconds > 0 { (seconds / 3600, (seconds % 3600) / 60) } else { (0, 0) };
    template.replace("%hours%", &hours.to_string()).replace("%minutes%", &minutes.to_string()).replace("%seconds%", &(seconds % 60).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_respect_text_names_the_respected_user() {
        assert_eq!(fill("%username% got a respect!", "Ana"), "Ana got a respect!");
        assert_eq!(fill("", "Ana"), "");
    }

    #[test]
    fn the_mute_time_splits_hours_minutes_and_seconds() {
        let template = "Muted for %hours%h %minutes%m %seconds%s";
        assert_eq!(mute_time(template, 3725), "Muted for 1h 2m 5s");
        assert_eq!(mute_time(template, 59), "Muted for 0h 0m 59s");
        assert_eq!(mute_time(template, 0), "Muted for 0h 0m 0s");
    }

    #[test]
    fn respect_and_mute_bubbles_are_notifications() {
        assert!(is_notification(RESPECT_PACKET) && is_notification(MUTE_KIND));
        assert!(!is_notification("chat"));
    }
}
