use assets::gamedata::Gamedata;
use plugins::api::{Expression, Friend, GroupEntry, RoomRights};
use plugins::objects::{Dance, Effect, Gender, HandItem, Look, Relationship, ShownGroup, User};
use proto::messages::{self, UnitKind};

use crate::host::State;
use crate::modules::game_avatar::{Unit, own_unit};

const FEMALE: &str = "f";
/// How the texts of the client with the names of the things for the hand begin.
pub const HAND_ITEM_NAME: &str = "handitem";
/// The same for the effects.
pub const EFFECT_NAME: &str = "fx_";
const EMPTY_HAND: u32 = 999_999;

pub fn look(figure: &str, gender: &str) -> Look {
    Look { figure: figure.to_owned(), gender: if gender.eq_ignore_ascii_case(FEMALE) { Gender::Female } else { Gender::Male } }
}

/// A text of the hotel in its language.
pub fn text(state: &State, key: &str) -> Option<String> {
    state.boot.as_ref()?.gamedata.texts.get(key)
}

/// The letter of the gender in the messages.
pub fn gender_code(gender: Gender) -> &'static str {
    if gender == Gender::Female { "F" } else { "M" }
}

pub fn count(number: i32) -> u32 {
    u32::try_from(number).unwrap_or_default()
}

fn numbered(gamedata: Option<&Gamedata>, prefix: &str, number: u32) -> String {
    gamedata.and_then(|gamedata| gamedata.texts.get(&format!("{prefix}{number}"))).unwrap_or_else(|| number.to_string())
}

pub fn hand_item(state: &State, number: u32) -> Option<HandItem> {
    let gamedata = state.boot.as_ref().map(|boot| &*boot.gamedata);
    (1..EMPTY_HAND).contains(&number).then(|| HandItem { number, name: numbered(gamedata, HAND_ITEM_NAME, number) })
}

pub fn effect(state: &State, number: u32) -> Option<Effect> {
    let gamedata = state.boot.as_ref().map(|boot| &*boot.gamedata);
    (number > 0).then(|| Effect { number, name: numbered(gamedata, EFFECT_NAME, number) })
}

pub fn dance(number: i32) -> Dance {
    match number {
        1 => Dance::Normal,
        2 => Dance::PogoMogo,
        3 => Dance::DuckFunk,
        4 => Dance::Rollie,
        _ => Dance::Stop,
    }
}

pub fn dance_number(dance: Dance) -> i32 {
    match dance {
        Dance::Normal => 1,
        Dance::PogoMogo => 2,
        Dance::DuckFunk => 3,
        Dance::Rollie => 4,
        _ => 0,
    }
}

pub fn expression_number(expression: Expression) -> Option<i32> {
    Some(match expression {
        Expression::Wave => 1,
        Expression::Kiss => 2,
        Expression::Laugh => 3,
        Expression::Sleep => 5,
        Expression::Jump => 6,
        Expression::ThumbUp => 7,
        Expression::SixSeven => 67,
        _ => return None,
    })
}

pub fn expression(number: i32) -> Option<Expression> {
    Expression::ALL.iter().copied().find(|&known| expression_number(known) == Some(number))
}

pub fn relationship(number: i32) -> Option<Relationship> {
    match number {
        1 => Some(Relationship::Heart),
        2 => Some(Relationship::Smile),
        3 => Some(Relationship::Skull),
        _ => None,
    }
}

pub fn relationship_number(relationship: Option<Relationship>) -> i32 {
    match relationship {
        Some(Relationship::Heart) => 1,
        Some(Relationship::Smile) => 2,
        Some(Relationship::Skull) => 3,
        _ => 0,
    }
}

pub fn rights(level: i32) -> RoomRights {
    match level {
        ..=0 => RoomRights::Visitor,
        1 => RoomRights::Rights,
        2 => RoomRights::Member,
        3 => RoomRights::Admin,
        4 => RoomRights::Owner,
        _ => RoomRights::Moderator,
    }
}

/// A user as a message tells of them, with what the client knows besides.
pub fn user_from(state: &State, info: &messages::RoomUnit, unit: Option<&Unit>) -> User {
    let friend = state.friends.get(&info.web_id);
    User {
        index: info.index,
        id: info.web_id,
        name: info.name.clone(),
        motto: info.motto.clone(),
        look: look(&info.figure, &info.sex),
        group: (info.group_id > 0).then(|| ShownGroup { id: info.group_id, name: info.group_name.clone() }),
        achievement_points: count(info.achievement_score),
        is_me: state.me.as_ref().is_some_and(|me| me.id == info.web_id),
        is_friend: friend.is_some(),
        relationship: friend.and_then(|friend| relationship(i32::from(friend.relationship_status))),
        is_ignored: state.social.is_ignored(info.web_id),
        is_staff: info.moderator,
        dance: dance(unit.and_then(|unit| unit.dance).map_or(0, i32::from)),
        is_typing: unit.is_some_and(|unit| unit.actions.typing),
        is_away: unit.is_some_and(|unit| unit.actions.sleeping),
        hand_item: unit.and_then(|unit| unit.carry).and_then(|carried| hand_item(state, carried.item)),
        effect: unit.and_then(|unit| effect(state, unit.effect.id)),
    }
}

pub fn user_of(state: &State, index: i32) -> Option<User> {
    let unit = state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User)?;
    Some(user_from(state, &unit.info, Some(unit)))
}

pub fn user_with_id(state: &State, id: i32) -> Option<User> {
    user_of(state, state.units.index_of_user(id)?)
}

pub fn me(state: &State) -> Option<User> {
    user_of(state, own_unit(state)?)
}

pub fn friend(friend: &messages::Friend) -> Friend {
    Friend {
        id: friend.id,
        name: friend.name.clone(),
        motto: friend.motto.clone(),
        look: Look { figure: friend.figure.clone(), gender: if friend.gender == 0 { Gender::Female } else { Gender::Male } },
        is_online: friend.online,
        can_be_followed: friend.following_allowed,
        relationship: relationship(i32::from(friend.relationship_status)),
    }
}

pub fn group_entry(group: messages::GroupEntry) -> GroupEntry {
    GroupEntry {
        id: group.group_id,
        name: group.name,
        badge: group.badge_code,
        is_favourite: group.favourite,
        owner: group.owner_id,
        has_forum: group.has_forum,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_player_chooses_comes_back_from_its_number() {
        for &known in Dance::ALL {
            assert_eq!(dance(dance_number(known)), known);
        }
        for &known in Relationship::ALL {
            assert_eq!(relationship(relationship_number(Some(known))), Some(known));
        }
        assert_eq!((relationship(0), relationship_number(None)), (None, 0));
        assert!(Expression::ALL.iter().all(|&expression| {
            expression_number(expression).is_some_and(|number| avatar::compose::Expression::from_id(number).is_some())
        }));
    }

    #[test]
    fn the_level_of_a_room_is_what_you_may_do() {
        let found: Vec<RoomRights> = (0..=5).map(rights).collect();
        assert_eq!(found, RoomRights::ALL);
    }

    #[test]
    fn genders_are_written_as_the_hotel_reads_them() {
        assert_eq!((look("hd-180-1", "f").gender, look("hd-180-1", "M").gender), (Gender::Female, Gender::Male));
        assert_eq!((gender_code(Gender::Female), gender_code(Gender::Male)), ("F", "M"));
    }
}
