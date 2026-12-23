use plugins::api::{GroupDoor, GroupRole};
use plugins::events::{Event, EventKind, Group, GroupMember, GroupMembers, MyGroups, Profile, SavedLook, Wardrobe};
use proto::messages::{
    self, ExtendedProfile, GroupDetails, GroupType, MemberRank, MembershipStatus, OnlineStatus, parse_guild_memberships,
};
use proto::wire::Reader;

use super::my_room::{read_bans, read_rights};
use super::pets::{read_care, read_orders};
use crate::modules::client_plugins::people::{count, group_entry, look};

/// What an answer is about when there is only one: it is yours.
pub const MINE: i32 = 0;

/// Something the hotel only sends when somebody asks for it.
pub struct Answer {
    pub name: &'static str,
    pub kind: EventKind,
    pub read: fn(&[u8]) -> Option<(i32, Event)>,
    /// The client would open a window with it, so it does not see what a plugin asked for.
    pub opens_window: bool,
}

const ANSWERS: &[Answer] = &[
    Answer { name: "ExtendedProfile", kind: EventKind::Profile, read: read_profile, opens_window: false },
    Answer { name: "Wardrobe", kind: EventKind::Wardrobe, read: read_wardrobe, opens_window: false },
    Answer { name: "GuildMemberships", kind: EventKind::MyGroups, read: read_groups, opens_window: false },
    Answer { name: "GroupDetails", kind: EventKind::Group, read: read_group, opens_window: false },
    Answer { name: "FlatControllers", kind: EventKind::RoomRights, read: read_rights, opens_window: false },
    Answer { name: "BannedUsersFromRoom", kind: EventKind::RoomBans, read: read_bans, opens_window: false },
    Answer { name: "PetInfo", kind: EventKind::PetCare, read: read_care, opens_window: true },
    Answer { name: "PetCommands", kind: EventKind::PetOrders, read: read_orders, opens_window: false },
    Answer { name: "GuildMembers", kind: EventKind::GroupMembers, read: read_members, opens_window: true },
];

pub fn answer(name: &str) -> Option<&'static Answer> {
    ANSWERS.iter().find(|answer| answer.name == name)
}

fn read_profile(body: &[u8]) -> Option<(i32, Event)> {
    let found = ExtendedProfile::parse(&mut Reader::new(body)).ok()?;
    let profile = Profile {
        id: found.user_id,
        name: found.name,
        motto: found.motto,
        figure: found.figure,
        created: found.creation_date,
        achievement_points: count(found.achievement_score),
        friends: count(found.friend_count),
        is_friend: found.is_friend,
        is_asked: found.friend_request_sent,
        is_online: match found.online {
            OnlineStatus::Online => Some(true),
            OnlineStatus::Offline => Some(false),
            OnlineStatus::Hidden | OnlineStatus::Other(_) => None,
        },
        seconds_away: u32::try_from(found.last_access_seconds).ok(),
        groups: found.groups.into_iter().map(group_entry).collect(),
        level: count(found.account_level),
        star_gems: count(found.star_gems),
        badges: count(found.total_badges),
        is_hidden: found.hidden,
    };
    Some((found.user_id, profile.into()))
}

fn read_wardrobe(body: &[u8]) -> Option<(i32, Event)> {
    let wardrobe = messages::Wardrobe::parse(&mut Reader::new(body)).ok()?;
    let looks = wardrobe.outfits.iter().map(|outfit| SavedLook { place: count(outfit.slot), look: look(&outfit.figure, &outfit.gender) });
    Some((MINE, Wardrobe { looks: looks.collect() }.into()))
}

fn read_groups(body: &[u8]) -> Option<(i32, Event)> {
    let groups = parse_guild_memberships(&mut Reader::new(body)).ok()?;
    Some((MINE, MyGroups { groups: groups.into_iter().map(group_entry).collect() }.into()))
}

fn read_group(body: &[u8]) -> Option<(i32, Event)> {
    let found = GroupDetails::parse(&mut Reader::new(body)).ok()?;
    let my_role = match found.status {
        _ if found.is_owner => GroupRole::Owner,
        _ if found.is_admin => GroupRole::Admin,
        MembershipStatus::Member => GroupRole::Member,
        MembershipStatus::Pending => GroupRole::Waiting,
        MembershipStatus::NotMember | MembershipStatus::Other(_) => GroupRole::Outsider,
    };
    let door = match found.kind {
        GroupType::Exclusive | GroupType::LargeExclusive => GroupDoor::OnRequest,
        GroupType::Private => GroupDoor::Closed,
        GroupType::Regular | GroupType::Large | GroupType::Other(_) => GroupDoor::Open,
    };
    let group = Group {
        id: found.group_id,
        name: found.name,
        description: found.description,
        badge: found.badge_code,
        room: found.room_id,
        room_name: found.room_name,
        owner: found.owner_name,
        created: found.creation_date,
        members: count(found.total_members),
        door,
        my_role,
        is_favourite: found.favourite,
        has_forum: found.has_board,
    };
    Some((group.id, group.into()))
}

fn role(rank: MemberRank) -> GroupRole {
    match rank {
        MemberRank::Owner => GroupRole::Owner,
        MemberRank::Admin => GroupRole::Admin,
        MemberRank::Member | MemberRank::Other(_) => GroupRole::Member,
        MemberRank::Pending => GroupRole::Waiting,
        MemberRank::Blocked => GroupRole::Blocked,
        MemberRank::Invited => GroupRole::Invited,
    }
}

fn read_members(body: &[u8]) -> Option<(i32, Event)> {
    let found = messages::GroupMembers::parse(&mut Reader::new(body)).ok()?;
    let members = found.entries.into_iter().map(|member| GroupMember {
        id: member.user_id,
        name: member.name,
        figure: member.figure,
        role: role(member.rank),
        since: member.member_since,
    });
    let members = GroupMembers {
        group: found.group_id,
        page: count(found.page_index),
        pages: count(found.total_entries).div_ceil(count(found.page_size).max(1)),
        total: count(found.total_entries),
        members: members.collect(),
    };
    Some((members.group, members.into()))
}

#[cfg(test)]
mod tests {
    use super::super::body_of;
    use super::*;

    #[test]
    fn a_profile_says_whom_it_is_about() {
        let sent =
            ExtendedProfile { user_id: 7, name: "Pip".into(), online: OnlineStatus::Hidden, last_access_seconds: -1, ..Default::default() };
        let Some((7, Event::Profile(profile))) = read_profile(&body_of(|w| sent.write(w))) else { panic!("no profile") };
        assert_eq!((profile.name.as_str(), profile.is_online, profile.seconds_away), ("Pip", None, None));
    }

    #[test]
    fn a_wardrobe_keeps_the_place_of_each_look() {
        let sent = body_of(|w| {
            w.int(1).int(1).int(3).str("hd-180-1").str("F");
        });
        let Some((MINE, Event::Wardrobe(wardrobe))) = read_wardrobe(&sent) else { panic!("no wardrobe") };
        assert_eq!(wardrobe.looks, [SavedLook { place: 3, look: look("hd-180-1", "F") }]);
    }
}
