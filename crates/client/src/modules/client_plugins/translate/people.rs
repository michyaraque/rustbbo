use plugins::events::{
    Badges, Danced, Doorbell, EffectChange, Event, EventKind, Expressed, HandItemChange, Renamed, Respected, UserAway, UserChange,
    UserTyping, Wear,
};
use proto::messages::{RespectNotification, UnitKind, UpdateFigureData, UserNameChanged, parse_units, parse_user_badges};
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::host::State;
use crate::modules::client_plugins::people::{
    count, dance, effect, expression, gender_code, hand_item, look, user_from, user_of, user_with_id,
};
use crate::modules::game_avatar::own_unit;

pub const USERS: &str = "Users";

pub const RECEIVED: &[Translation] = &[
    Translation::told("UserRemove", EventKind::UserLeft, read_departure),
    Translation::told("UserChange", EventKind::UserChanged, read_change),
    Translation::told("UserNameChanged", EventKind::UserRenamed, read_name),
    Translation::told("Dance", EventKind::UserDanced, read_dance),
    Translation::told("Expression", EventKind::UserExpressed, read_expression),
    Translation::told("AvatarEffect", EventKind::UserEffect, read_effect),
    Translation::told("Doorbell", EventKind::Doorbell, read_doorbell),
    Translation::told("UserTyping", EventKind::UserTyping, read_typing),
    Translation::told("Sleep", EventKind::UserAway, read_sleep),
    Translation::told("CarryObject", EventKind::UserHandItem, read_hand_item),
    Translation::told("RespectNotification", EventKind::UserRespected, read_respect),
    Translation::told("UserBadges", EventKind::Badges, read_badges),
];

pub const SENT: &[Translation] = &[Translation { name: "UpdateFigureData", kind: EventKind::Wear, read: read_wear, write: write_wear }];

/// Those who enter while you are in the room. The hotel tells of everybody at once when it is you who enters.
pub fn arrivals(state: &State, body: &[u8]) -> Vec<Event> {
    let Some(own) = own_unit(state) else { return Vec::new() };
    let units = parse_units(&mut Reader::new(body)).unwrap_or_default();
    if units.iter().any(|unit| unit.index == own) {
        return Vec::new();
    }
    let new = units.iter().filter(|unit| unit.kind == UnitKind::User && state.units.get(unit.index).is_none());
    new.map(|unit| Event::UserEntered(user_from(state, unit, None))).collect()
}

fn read_departure(state: &State, body: &[u8]) -> Option<Event> {
    let index = Reader::new(body).str().ok()?.trim().parse().ok()?;
    user_of(state, index).filter(|user| !user.is_me).map(Event::UserLeft)
}

fn read_change(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let before = user_of(state, r.int().ok()?)?;
    let (figure, gender, motto, points) = (r.string().ok()?, r.string().ok()?, r.string().ok()?, r.int().ok()?);
    let mut user = before.clone();
    (user.look, user.motto, user.achievement_points) = (look(&figure, &gender), motto, count(points));
    (user != before).then(|| UserChange { user, before }.into())
}

fn read_name(state: &State, body: &[u8]) -> Option<Event> {
    let change = UserNameChanged::parse(&mut Reader::new(body)).ok()?;
    let mut user = user_with_id(state, change.web_id)?;
    let before = std::mem::replace(&mut user.name, change.new_name);
    Some(Renamed { user, before }.into())
}

fn read_dance(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let mut user = user_of(state, r.int().ok()?)?;
    user.dance = dance(r.int().ok()?);
    let dance = user.dance;
    Some(Danced { user, dance }.into())
}

fn read_expression(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let (index, number) = (r.int().ok()?, r.int().ok()?);
    let expression = expression(number)?;
    Some(Expressed { user: user_of(state, index)?, expression }.into())
}

fn read_effect(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let mut user = user_of(state, r.int().ok()?)?;
    let now = effect(state, count(r.int().ok()?));
    let before = std::mem::replace(&mut user.effect, now.clone());
    (before != now).then(|| EffectChange { user, effect: now }.into())
}

/// The hotel says it without a name to the one who waits outside.
fn read_doorbell(state: &State, body: &[u8]) -> Option<Event> {
    let name = Reader::new(body).string().ok().filter(|name| !name.is_empty() && state.room.is_some())?;
    Some(Doorbell::new(name).into())
}

fn read_typing(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let mut user = user_of(state, r.int().ok()?)?;
    let is_typing = r.int().ok()? == 1;
    user.is_typing = is_typing;
    Some(UserTyping { user, is_typing }.into())
}

fn read_sleep(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let mut user = user_of(state, r.int().ok()?)?;
    let is_away = r.bool().ok()?;
    user.is_away = is_away;
    Some(UserAway { user, is_away }.into())
}

fn read_hand_item(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let mut user = user_of(state, r.int().ok()?)?;
    let item = hand_item(state, count(r.int().ok()?));
    user.hand_item.clone_from(&item);
    Some(HandItemChange { user, item }.into())
}

fn read_respect(state: &State, body: &[u8]) -> Option<Event> {
    let respect = RespectNotification::parse(&mut Reader::new(body)).ok()?;
    Some(Respected { user: user_with_id(state, respect.user_id)?, total: count(respect.respect_total) }.into())
}

fn read_badges(_: &State, body: &[u8]) -> Option<Event> {
    let mut worn = parse_user_badges(&mut Reader::new(body)).ok()?;
    worn.badges.sort_by_key(|badge| badge.slot);
    Some(Badges { id: worn.user_id, badges: worn.badges.into_iter().map(|badge| badge.code).collect() }.into())
}

fn read_wear(_: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let (gender, figure) = (r.str().ok()?, r.str().ok()?);
    Some(Wear::new(look(&figure, &gender)).into())
}

fn write_wear(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::Wear(wear) = event else { return None };
    let update = UpdateFigureData { figure: wear.look.figure.clone(), gender: gender_code(wear.look.gender).to_owned() };
    Some(body_of(|w| proto::messages::Outgoing::write(&update, w)))
}

#[cfg(test)]
mod tests {
    use plugins::objects::{Gender, Look};

    use super::*;

    #[test]
    fn a_look_goes_out_as_the_plugin_left_it() {
        let worn = Wear::new(Look::new("hd-180-1", Gender::Female));
        let sent = write_wear(&[], &worn.clone().into()).expect("a look");
        let mut r = Reader::new(&sent);
        assert_eq!((r.string().as_deref(), r.string().as_deref()), (Ok("F"), Ok("hd-180-1")));
    }
}
