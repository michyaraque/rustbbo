use crate::wire::{Reader, WireResult, Writer};

pub trait Outgoing {
    const NAME: &'static str;
    fn write(&self, w: &mut Writer);
}

macro_rules! user_id_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty(pub i32);

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, w: &mut Writer) {
                w.int(self.0);
            }
        }
    )*};
}

pub(crate) use user_id_message;

user_id_message!(
    KickUser,
    AssignRights,
    AmbassadorAlert,
    PassCarryItem,
    RespectUser,
    IgnoreUser,
    UnignoreUser,
    OpenTrading,
    GetRelationshipStatusInfo,
    GetSelectedBadges,
);

macro_rules! empty_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty;

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, _: &mut Writer) {}
        }
    )*};
}

pub(crate) use empty_message;

empty_message!(ReplenishRespect, GetIgnoredUsers, FriendRequestQuestComplete);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanDuration {
    Hour,
    Day,
    Permanent,
}

impl BanDuration {
    pub fn code(self) -> &'static str {
        match self {
            BanDuration::Hour => "RWUAM_BAN_USER_HOUR",
            BanDuration::Day => "RWUAM_BAN_USER_DAY",
            BanDuration::Permanent => "RWUAM_BAN_USER_PERM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BanUserWithDuration {
    pub user_id: i32,
    pub room_id: i32,
    pub duration: BanDuration,
}

impl Outgoing for BanUserWithDuration {
    const NAME: &'static str = "BanUserWithDuration";
    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.room_id).str(self.duration.code());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MuteUser {
    pub user_id: i32,
    pub room_id: i32,
    pub minutes: i32,
}

impl Outgoing for MuteUser {
    const NAME: &'static str = "MuteUser";
    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.room_id).int(self.minutes);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnmuteUser {
    pub user_id: i32,
    pub room_id: i32,
}

impl Outgoing for UnmuteUser {
    const NAME: &'static str = "UnmuteUser";
    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.room_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveRights(pub Vec<i32>);

impl Outgoing for RemoveRights {
    const NAME: &'static str = "RemoveRights";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for id in &self.0 {
            w.int(*id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetExtendedProfile {
    pub user_id: i32,
    pub open: bool,
}

impl Outgoing for GetExtendedProfile {
    const NAME: &'static str = "GetExtendedProfile";
    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).bool(self.open);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeMotto(pub String);

impl Outgoing for ChangeMotto {
    const NAME: &'static str = "ChangeMotto";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestFriend(pub String);

impl Outgoing for RequestFriend {
    const NAME: &'static str = "RequestFriend";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetRelationshipStatus {
    pub friend_id: i32,
    pub status: i32,
}

impl Outgoing for SetRelationshipStatus {
    const NAME: &'static str = "SetRelationshipStatus";
    fn write(&self, w: &mut Writer) {
        w.int(self.friend_id).int(self.status);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IgnoreResult {
    Ignored(i32),
    IgnoredReplacingOldest(i32),
    Unignored(i32),
    Other(i32, i32),
}

impl IgnoreResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (result, user) = (r.int()?, r.int()?);
        Ok(match result {
            1 => IgnoreResult::Ignored(user),
            2 => IgnoreResult::IgnoredReplacingOldest(user),
            3 => IgnoreResult::Unignored(user),
            other => IgnoreResult::Other(other, user),
        })
    }

    pub fn write(&self, w: &mut Writer) {
        let (result, user) = match *self {
            IgnoreResult::Ignored(u) => (1, u),
            IgnoreResult::IgnoredReplacingOldest(u) => (2, u),
            IgnoreResult::Unignored(u) => (3, u),
            IgnoreResult::Other(r, u) => (r, u),
        };
        w.int(result).int(user);
    }

    pub fn apply(self, ignored: &mut Vec<i32>) {
        match self {
            IgnoreResult::Ignored(u) => {
                if !ignored.contains(&u) {
                    ignored.push(u);
                }
            }
            IgnoreResult::IgnoredReplacingOldest(u) => {
                if !ignored.contains(&u) {
                    ignored.push(u);
                }
                if !ignored.is_empty() {
                    ignored.remove(0);
                }
            }
            IgnoreResult::Unignored(u) => ignored.retain(|&i| i != u),
            IgnoreResult::Other(..) => {}
        }
    }
}

pub fn parse_ignored_users(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationshipStatus {
    pub status: i32,
    pub friend_count: i32,
    pub random_friend_id: i32,
    pub random_friend_name: String,
    pub random_friend_figure: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationshipStatusInfo {
    pub user_id: i32,
    pub statuses: Vec<RelationshipStatus>,
}

impl RelationshipStatusInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let user_id = r.int()?;
        let statuses = (0..r.int()?.max(0))
            .map(|_| {
                Ok(RelationshipStatus {
                    status: r.int()?,
                    friend_count: r.int()?,
                    random_friend_id: r.int()?,
                    random_friend_name: r.string()?,
                    random_friend_figure: r.string()?,
                })
            })
            .collect::<WireResult<_>>()?;
        Ok(Self { user_id, statuses })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.statuses.len() as i32);
        for s in &self.statuses {
            w.int(s.status).int(s.friend_count).int(s.random_friend_id).str(&s.random_friend_name).str(&s.random_friend_figure);
        }
    }

    pub fn get(&self, status: i32) -> Option<&RelationshipStatus> {
        self.statuses.iter().find(|s| s.status == status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body<M: Outgoing>(m: &M) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        m.write(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn moderation_messages_follow_the_reference_field_order() {
        let ban = body(&BanUserWithDuration { user_id: 7, room_id: 9, duration: BanDuration::Day });
        let mut r = Reader::new(&ban);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.string().unwrap()), (7, 9, "RWUAM_BAN_USER_DAY".to_string()));
        let mute = body(&MuteUser { user_id: 7, room_id: 9, minutes: 5 });
        let mut r = Reader::new(&mute);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.int().unwrap()), (7, 9, 5));
        let rights = body(&RemoveRights(vec![3]));
        let mut r = Reader::new(&rights);
        assert_eq!((r.int().unwrap(), r.int().unwrap()), (1, 3));
        assert_eq!(KickUser::NAME, "KickUser");
        assert_eq!(body(&ReplenishRespect), Vec::<u8>::new());
    }

    #[test]
    fn ignore_results_update_the_list_like_the_reference() {
        let mut ignored = vec![1, 2];
        IgnoreResult::Ignored(3).apply(&mut ignored);
        IgnoreResult::Ignored(3).apply(&mut ignored);
        assert_eq!(ignored, vec![1, 2, 3]);
        IgnoreResult::IgnoredReplacingOldest(4).apply(&mut ignored);
        assert_eq!(ignored, vec![2, 3, 4]);
        IgnoreResult::Unignored(3).apply(&mut ignored);
        assert_eq!(ignored, vec![2, 4]);
    }

    #[test]
    fn relationship_info_round_trips() {
        let info = RelationshipStatusInfo {
            user_id: 5,
            statuses: vec![RelationshipStatus {
                status: 1,
                friend_count: 3,
                random_friend_id: 8,
                random_friend_name: "Pip".into(),
                random_friend_figure: "hd-180-1".into(),
            }],
        };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        info.write(&mut w);
        w.finish();
        let parsed = RelationshipStatusInfo::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(parsed, info);
        assert_eq!(parsed.get(1).map(|s| s.friend_count), Some(3));
        assert!(parsed.get(2).is_none());
    }
}
