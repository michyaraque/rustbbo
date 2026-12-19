use crate::messages::Outgoing;
use crate::messages::users::user_id_message;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnlineStatus {
    #[default]
    Offline,
    Online,
    Hidden,
    Other(i8),
}

impl OnlineStatus {
    pub fn from_wire(v: i8) -> Self {
        match v {
            0 => Self::Offline,
            1 => Self::Online,
            2 => Self::Hidden,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i8 {
        match self {
            Self::Offline => 0,
            Self::Online => 1,
            Self::Hidden => 2,
            Self::Other(v) => v,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroupEntry {
    pub group_id: i32,
    pub name: String,
    pub badge_code: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub favourite: bool,
    pub owner_id: i32,
    pub has_forum: bool,
}

impl GroupEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            group_id: r.int()?,
            name: r.string()?,
            badge_code: r.string()?,
            primary_color: r.string()?,
            secondary_color: r.string()?,
            favourite: r.bool()?,
            owner_id: r.int()?,
            has_forum: r.bool()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).str(&self.name).str(&self.badge_code).str(&self.primary_color).str(&self.secondary_color);
        w.bool(self.favourite).int(self.owner_id).bool(self.has_forum);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgeRarityCount {
    pub rarity: i8,
    pub count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtendedProfile {
    pub user_id: i32,
    pub name: String,
    pub figure: String,
    pub motto: String,
    pub creation_date: String,
    pub achievement_score: i32,
    pub friend_count: i32,
    pub is_friend: bool,
    pub friend_request_sent: bool,
    pub online: OnlineStatus,
    pub groups: Vec<GroupEntry>,
    pub last_access_seconds: i32,
    pub open_window: bool,
    pub hidden: bool,
    pub account_level: i32,
    pub secondary_level: i32,
    pub star_gems: i32,
    pub ambassador: bool,
    pub banned: bool,
    pub total_badges: i32,
    pub achievement_level: i32,
    pub rarity_counts: Vec<BadgeRarityCount>,
    pub total_badges_rank: i32,
}

impl ExtendedProfile {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (user_id, name, figure, motto, creation_date) = (r.int()?, r.string()?, r.string()?, r.string()?, r.string()?);
        let (achievement_score, friend_count, is_friend, friend_request_sent) = (r.int()?, r.int()?, r.bool()?, r.bool()?);
        let online = OnlineStatus::from_wire(r.byte()?);
        let groups = (0..r.int()?.max(0)).map(|_| GroupEntry::parse(r)).collect::<WireResult<_>>()?;
        let (last_access_seconds, open_window, hidden) = (r.int()?, r.bool()?, r.bool()?);
        let (account_level, secondary_level, star_gems) = (r.int()?, r.int()?, r.int()?);
        let (ambassador, banned, total_badges, achievement_level) = (r.bool()?, r.bool()?, r.int()?, r.int()?);
        let rarity_counts =
            (0..r.int()?.max(0)).map(|_| Ok(BadgeRarityCount { rarity: r.byte()?, count: r.int()? })).collect::<WireResult<_>>()?;
        Ok(Self {
            user_id,
            name,
            figure,
            motto,
            creation_date,
            achievement_score,
            friend_count,
            is_friend,
            friend_request_sent,
            online,
            groups,
            last_access_seconds,
            open_window,
            hidden,
            account_level,
            secondary_level,
            star_gems,
            ambassador,
            banned,
            total_badges,
            achievement_level,
            rarity_counts,
            total_badges_rank: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.name).str(&self.figure).str(&self.motto).str(&self.creation_date);
        w.int(self.achievement_score).int(self.friend_count).bool(self.is_friend).bool(self.friend_request_sent);
        w.byte(self.online.to_wire()).int(self.groups.len() as i32);
        for g in &self.groups {
            g.write(w);
        }
        w.int(self.last_access_seconds).bool(self.open_window).bool(self.hidden);
        w.int(self.account_level).int(self.secondary_level).int(self.star_gems);
        w.bool(self.ambassador).bool(self.banned).int(self.total_badges).int(self.achievement_level);
        w.int(self.rarity_counts.len() as i32);
        for c in &self.rarity_counts {
            w.byte(c.rarity).int(c.count);
        }
        w.int(self.total_badges_rank);
    }

    pub fn group(&self, group_id: i32) -> Option<&GroupEntry> {
        self.groups.iter().find(|g| g.group_id == group_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetExtendedProfileByName(pub String);

impl Outgoing for GetExtendedProfileByName {
    const NAME: &'static str = "GetExtendedProfileByName";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

user_id_message!(SelectFavouriteGroup, DeselectFavouriteGroup, BlockUser, UnblockUser);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetGroupDetails {
    pub group_id: i32,
    pub open: bool,
}

impl Outgoing for GetGroupDetails {
    const NAME: &'static str = "GetGroupDetails";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).bool(self.open);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockListInit;

impl Outgoing for BlockListInit {
    const NAME: &'static str = "BlockListInit";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockUpdate {
    Blocked(i32),
    Unblocked(i32),
    Other(i32, i32),
}

impl BlockUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (result, user) = (r.int()?, r.int()?);
        Ok(match result {
            1 => Self::Blocked(user),
            0 => Self::Unblocked(user),
            other => Self::Other(other, user),
        })
    }

    pub fn write(&self, w: &mut Writer) {
        let (result, user) = match *self {
            Self::Blocked(u) => (1, u),
            Self::Unblocked(u) => (0, u),
            Self::Other(r, u) => (r, u),
        };
        w.int(result).int(user);
    }
}

pub fn parse_block_list(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn parse_guild_memberships(r: &mut Reader) -> WireResult<Vec<GroupEntry>> {
    (0..r.int()?.max(0)).map(|_| GroupEntry::parse(r)).collect()
}

pub fn write_guild_memberships(w: &mut Writer, guilds: &[GroupEntry]) {
    w.int(guilds.len() as i32);
    for g in guilds {
        g.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn extended_profiles_round_trip_in_reference_order() {
        let profile = ExtendedProfile {
            user_id: 5,
            name: "Pim".into(),
            figure: "hd-180-1".into(),
            motto: "hello".into(),
            creation_date: "01-02-2020".into(),
            achievement_score: 40,
            friend_count: 3,
            is_friend: true,
            online: OnlineStatus::Hidden,
            groups: vec![GroupEntry { group_id: 2, name: "Club".into(), favourite: true, has_forum: true, ..GroupEntry::default() }],
            last_access_seconds: -1,
            open_window: true,
            account_level: 9,
            star_gems: 12,
            total_badges: 30,
            rarity_counts: vec![BadgeRarityCount { rarity: 2, count: 4 }],
            total_badges_rank: -1,
            ..ExtendedProfile::default()
        };
        let parsed = ExtendedProfile::parse(&mut Reader::new(&body(|w| profile.write(w)))).unwrap();
        assert_eq!(parsed, profile);
        assert_eq!(parsed.group(2).map(|g| g.favourite), Some(true));
    }

    #[test]
    fn block_updates_follow_the_reference_codes() {
        let b = body(|w| {
            w.int(1).int(9).int(0).int(9);
        });
        let mut r = Reader::new(&b);
        assert_eq!(BlockUpdate::parse(&mut r).unwrap(), BlockUpdate::Blocked(9));
        assert_eq!(BlockUpdate::parse(&mut r).unwrap(), BlockUpdate::Unblocked(9));
        assert_eq!(SelectFavouriteGroup::NAME, "SelectFavouriteGroup");
    }
}
