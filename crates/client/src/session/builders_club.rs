use proto::messages::{BuildersClubSubscriptionStatus, UnitKind};

use crate::host::State;

pub const ENABLED: &str = "builders.club.enabled";
pub const GROUP_ROOM_PLACEMENT: &str = "builders.club.furniture.placement.group.room.enabled";
pub const SEARCH_PAGE: i32 = -12345678;
const GUILD_ADMIN: i32 = 3;
const MODERATOR: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceableStatus {
    Okay,
    MissingOffer,
    FurniLimitReached,
    NotInRoom,
    NotRoomOwnerOrGroupAdmin,
    GuildRoom,
    VisitorsInRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertSource {
    Catalog,
    Infostand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuilderInsert {
    pub source: InsertSource,
    pub page_id: i32,
    pub offer_id: i32,
    pub extra: String,
    pub keep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Member,
    Grace,
    Trial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembershipChange {
    InGrace,
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomFacts {
    pub in_room: bool,
    pub owner: bool,
    pub guild_room: bool,
    pub level: i32,
    pub visitors: bool,
    pub group_rooms_allowed: bool,
}

#[derive(Debug)]
pub struct BuildersClub {
    status: BuildersClubSubscriptionStatus,
    updated_at: f64,
    pub furni_count: i32,
    pub guild_room: Option<(i32, bool)>,
    pub insert: Option<BuilderInsert>,
    member: bool,
    in_grace: bool,
    pub revision: u32,
}

impl Default for BuildersClub {
    fn default() -> Self {
        Self {
            status: BuildersClubSubscriptionStatus::default(),
            updated_at: 0.0,
            furni_count: -1,
            guild_room: None,
            insert: None,
            member: false,
            in_grace: false,
            revision: 0,
        }
    }
}

impl BuildersClub {
    pub fn set_status(&mut self, status: BuildersClubSubscriptionStatus, now: f64) {
        self.status = status;
        self.updated_at = now;
        self.revision += 1;
    }

    pub fn set_furni_count(&mut self, count: i32) {
        self.furni_count = count;
        self.revision += 1;
    }

    pub fn seconds_left(&self, now: f64) -> f64 {
        self.status.seconds_left as f64 - (now - self.updated_at)
    }

    pub fn seconds_left_with_grace(&self, now: f64) -> f64 {
        self.status.seconds_left_with_grace as f64 - (now - self.updated_at)
    }

    pub fn furni_limit(&self) -> i32 {
        self.status.furni_limit
    }

    pub fn near_expiry(&self, now: f64) -> bool {
        let near = |s: f64| s > -3.0 && s < 200.0;
        near(self.seconds_left(now)) || near(self.seconds_left_with_grace(now))
    }

    pub fn refresh(&mut self, now: f64) -> (Membership, Option<MembershipChange>) {
        let (left, grace) = (self.seconds_left(now), self.seconds_left_with_grace(now));
        let change = if self.member && left <= 0.0 && grace > 0.0 {
            Some(MembershipChange::InGrace)
        } else if self.in_grace && grace <= 0.0 {
            Some(MembershipChange::Expired)
        } else {
            None
        };
        self.member = left > 0.0;
        self.in_grace = grace > 0.0;
        let membership = match (self.member, self.in_grace) {
            (true, _) => Membership::Member,
            (false, true) => Membership::Grace,
            _ => Membership::Trial,
        };
        (membership, change)
    }

    pub fn room_status(&self, facts: RoomFacts, now: f64) -> PlaceableStatus {
        if !facts.in_room {
            return PlaceableStatus::NotInRoom;
        }
        if !facts.owner && facts.guild_room && !facts.group_rooms_allowed {
            return PlaceableStatus::GuildRoom;
        }
        if facts.level < GUILD_ADMIN {
            return PlaceableStatus::NotRoomOwnerOrGroupAdmin;
        }
        if self.seconds_left(now) <= 0.0 && facts.visitors {
            return PlaceableStatus::VisitorsInRoom;
        }
        PlaceableStatus::Okay
    }

    pub fn offer_status(&self, has_offer: bool, facts: RoomFacts, now: f64) -> PlaceableStatus {
        if !has_offer {
            return PlaceableStatus::MissingOffer;
        }
        if self.furni_count < 0 || self.furni_count >= self.furni_limit() {
            return PlaceableStatus::FurniLimitReached;
        }
        self.room_status(facts, now)
    }

    pub fn can_place(&self, facts: RoomFacts, now: f64) -> bool {
        self.room_status(facts, now) == PlaceableStatus::Okay
    }
}

fn flag(state: &State, key: &str) -> bool {
    state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| matches!(v.as_str(), "1" | "true"))
}

pub fn switched_on(state: &State) -> bool {
    flag(state, ENABLED)
}

pub fn enabled(state: &State) -> bool {
    state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR) || switched_on(state)
}

pub fn room_facts(state: &State) -> RoomFacts {
    let Some(room) = state.room.as_ref() else { return RoomFacts::default() };
    let me = state.me.as_ref().map_or(-1, |m| m.id);
    let visitors = state.units.map.values().any(|u| u.info.kind == UnitKind::User && u.info.web_id != me && !u.info.moderator);
    RoomFacts {
        in_room: true,
        owner: room.rights.owner,
        guild_room: state.builders_club.guild_room.is_some_and(|(id, guild)| id == room.room_id && guild),
        level: state.controller_level(),
        visitors,
        group_rooms_allowed: flag(state, GROUP_ROOM_PLACEMENT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn club(seconds: i32, limit: i32, count: i32) -> BuildersClub {
        let mut c = BuildersClub::default();
        c.set_status(
            BuildersClubSubscriptionStatus {
                seconds_left: seconds,
                furni_limit: limit,
                max_furni_limit: 100,
                seconds_left_with_grace: seconds + 60,
            },
            10.0,
        );
        c.set_furni_count(count);
        c
    }

    const OWNER: RoomFacts =
        RoomFacts { in_room: true, owner: true, guild_room: false, level: 4, visitors: false, group_rooms_allowed: false };

    #[test]
    fn placement_follows_the_reference_order_of_checks() {
        let c = club(100, 50, 3);
        assert_eq!(c.offer_status(false, OWNER, 10.0), PlaceableStatus::MissingOffer);
        assert_eq!(club(100, 50, 50).offer_status(true, OWNER, 10.0), PlaceableStatus::FurniLimitReached);
        assert_eq!(club(100, 50, -1).offer_status(true, OWNER, 10.0), PlaceableStatus::FurniLimitReached);
        assert_eq!(c.offer_status(true, RoomFacts::default(), 10.0), PlaceableStatus::NotInRoom);
        let guild = RoomFacts { owner: false, guild_room: true, level: 3, ..OWNER };
        assert_eq!(c.room_status(guild, 10.0), PlaceableStatus::GuildRoom);
        assert_eq!(c.room_status(RoomFacts { group_rooms_allowed: true, ..guild }, 10.0), PlaceableStatus::Okay);
        assert_eq!(c.room_status(RoomFacts { level: 1, ..OWNER }, 10.0), PlaceableStatus::NotRoomOwnerOrGroupAdmin);
        let crowded = RoomFacts { visitors: true, ..OWNER };
        assert_eq!(c.room_status(crowded, 10.0), PlaceableStatus::Okay);
        assert_eq!(c.room_status(crowded, 200.0), PlaceableStatus::VisitorsInRoom);
    }

    #[test]
    fn membership_moves_from_member_to_grace_to_expired() {
        let mut c = club(100, 50, 0);
        assert_eq!(c.refresh(10.0), (Membership::Member, None));
        assert_eq!(c.refresh(120.0), (Membership::Grace, Some(MembershipChange::InGrace)));
        assert_eq!(c.refresh(200.0), (Membership::Trial, Some(MembershipChange::Expired)));
        assert_eq!(c.refresh(300.0), (Membership::Trial, None));
        assert!(c.near_expiry(10.0));
    }
}
