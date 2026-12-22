use proto::messages::{
    Chat as ChatMessage, HandItemReceived, SpecialSystemChat, PetRespectNotification, PetSupplementedNotification, RemainingMutePeriod, RespectNotification, RoomUnit, SupplementKind, UnitKind,
};
use proto::wire::Reader;

use crate::modules::game_chat::bubble::ChatKind;
use crate::content::localization::Params;
use crate::host::State;

pub const RESPECT_PACKET: &str = "RespectNotification";
pub const RESPECT_KIND: &str = "respect";
pub const MUTE_PACKET: &str = "RemainingMutePeriod";
pub const MUTE_KIND: &str = "mute";
pub const PET_RESPECT_PACKET: &str = "PetRespectNotification";
pub const PET_SUPPLEMENT_PACKET: &str = "PetSupplementedNotification";
pub const HAND_ITEM_PACKET: &str = "HandItemReceived";
pub const SPECIAL_PACKET: &str = "SpecialSystemChat";
const PET_RESPECT_KEY: &str = "widget.chatbubble.petrespect";
const PET_TREAT_KEY: &str = "widget.chatbubble.pettreat";
pub const GENERIC_STYLE: i32 = 1;
const RESPECT_KEY: &str = "widgets.chatbubble.respect";
const HAND_ITEM_KEY: &str = "widget.chatbubble.handitem";
const SIX_SEVEN: i32 = 67;
const SIX_SEVEN_TEXT: &str = "<b>6666666...  77777777777777...</b>";
const MUTE_KEY: &str = "widget.chatbubble.mutetime";

pub fn is_notification(kind: &str) -> bool {
    matches!(kind, RESPECT_KIND | RESPECT_PACKET | MUTE_KIND | MUTE_PACKET | PET_RESPECT_PACKET | PET_SUPPLEMENT_PACKET | HAND_ITEM_PACKET | SPECIAL_PACKET)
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
        PET_RESPECT_PACKET => pet_respected(state, r),
        PET_SUPPLEMENT_PACKET => pet_supplemented(state, r),
        HAND_ITEM_PACKET => hand_item_received(state, r),
        SPECIAL_PACKET => special(r),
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

fn find(state: &State, kind: UnitKind, id: i32) -> Option<&RoomUnit> {
    state.units.map.values().map(|unit| &unit.info).find(|info| info.kind == kind && info.web_id == id)
}

fn pet_respected(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = PetRespectNotification::parse(r).ok()?;
    let pet = find(state, UnitKind::Pet, n.pet_id)?;
    let key = if n.is_treat() { PET_TREAT_KEY } else { PET_RESPECT_KEY };
    Some(ChatMessage { index: pet.index, text: text(state, key).fill_param("petname", &pet.name), gesture: 0, style: GENERIC_STYLE })
}

fn supplement_key(kind: SupplementKind) -> &'static str {
    match kind {
        SupplementKind::Revive => "widget.chatbubble.petrevived",
        SupplementKind::RebreedFertilizer => "widget.chatbubble.petrefertilized",
        SupplementKind::SpeedFertilizer => "widget.chatbubble.petspeedfertilized",
    }
}

fn pet_supplemented(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = PetSupplementedNotification::parse(r).ok()?;
    let pet = find(state, UnitKind::Pet, n.pet_id)?;
    let user = find(state, UnitKind::User, n.user_id).map_or("", |user| &user.name);
    let text = text(state, supplement_key(n.kind)).fill_param("petName", &pet.name).fill_param("userName", user);
    Some(ChatMessage { index: pet.index, text, gesture: 0, style: GENERIC_STYLE })
}

fn hand_item_received(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = HandItemReceived::parse(r).ok()?;
    let giver = &state.units.get(n.giver_index)?.info;
    let key = format!("handitem{}", n.item);
    let item = Some(text(state, &key)).filter(|name| !name.is_empty()).unwrap_or(key);
    let text = text(state, HAND_ITEM_KEY).fill_param("username", &giver.name).fill_param("handitem", &item);
    Some(ChatMessage { index: giver.index, text, gesture: 0, style: GENERIC_STYLE })
}

fn special(r: &mut Reader) -> Option<ChatMessage> {
    let n = SpecialSystemChat::parse(r).ok()?;
    let text = if n.kind == SIX_SEVEN { SIX_SEVEN_TEXT } else { "" };
    Some(ChatMessage { index: n.user_index, text: text.into(), gesture: 0, style: GENERIC_STYLE })
}

fn fill(template: &str, name: &str) -> String {
    template.fill_param("username", name)
}

fn mute_time(template: &str, seconds: i32) -> String {
    let (hours, minutes) = if seconds > 0 { (seconds / 3600, (seconds % 3600) / 60) } else { (0, 0) };
    template.fill_param("hours", &hours.to_string()).fill_param("minutes", &minutes.to_string()).fill_param("seconds", &(seconds % 60).to_string())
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
        assert!(is_notification(PET_RESPECT_PACKET));
        assert_eq!(supplement_key(SupplementKind::SpeedFertilizer), "widget.chatbubble.petspeedfertilized");
    }
}
