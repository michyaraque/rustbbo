use proto::messages::RoomModeration;

pub const NOT_CONTROLLER: i32 = 0;
pub const ROOM_CONTROLLER: i32 = 1;
pub const GUILD_MEMBER: i32 = 2;
pub const GUILD_ADMIN: i32 = 3;
pub const ROOM_OWNER: i32 = 4;

pub const NO_TRADING: i32 = 0;
pub const CONTROLLER_TRADING: i32 = 1;
pub const FREE_TRADING: i32 = 2;

const NO_GROUP_ROLE: i32 = 0;
const INVITING_ROLES: [i32; 2] = [1, 2];

const WHO_GUILD_ADMINS: i32 = 4;
const WHO_RIGHTS_HOLDERS: i32 = 1;
const WHO_RIGHTS_OR_GUILD_ADMINS: i32 = 5;
const WHO_EVERYBODY: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeReason {
    #[default]
    Ok,
    Shutdown,
    NoTradingRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomContext {
    pub room_id: i32,
    pub am_i_owner: bool,
    pub my_level: i32,
    pub guild_room: bool,
    pub trade_mode: i32,
    pub moderation: Option<RoomModeration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Peer {
    pub target_level: i32,
    pub is_friend: bool,
    pub is_ignored: bool,
    pub is_blocked: bool,
    pub can_be_asked_as_friend: bool,
    pub can_be_invited: bool,
    pub respect_left: i32,
    pub respect_replenishes_left: i32,
    pub system_shutdown: bool,
}

pub fn may_invite(own_group_role: i32, target_group_role: i32) -> bool {
    INVITING_ROLES.contains(&own_group_role) && target_group_role == NO_GROUP_ROLE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AvatarInfo {
    pub am_i_owner: bool,
    pub my_level: i32,
    pub target_level: i32,
    pub guild_room: bool,
    pub is_friend: bool,
    pub is_ignored: bool,
    pub is_blocked: bool,
    pub can_be_asked_as_friend: bool,
    pub can_be_invited: bool,
    pub can_be_kicked: bool,
    pub can_be_banned: bool,
    pub can_be_muted: bool,
    pub can_trade: bool,
    pub trade_reason: TradeReason,
    pub respect_left: i32,
    pub respect_replenishes_left: i32,
}

impl AvatarInfo {
    pub fn peer(room: RoomContext, peer: Peer) -> Self {
        let mut info = AvatarInfo {
            am_i_owner: room.am_i_owner,
            my_level: room.my_level,
            target_level: peer.target_level,
            guild_room: room.guild_room,
            is_friend: peer.is_friend,
            is_ignored: peer.is_ignored,
            is_blocked: peer.is_blocked,
            can_be_asked_as_friend: peer.can_be_asked_as_friend,
            can_be_invited: room.guild_room && peer.can_be_invited,
            respect_left: peer.respect_left,
            respect_replenishes_left: peer.respect_replenishes_left,
            ..AvatarInfo::default()
        };
        if let Some(settings) = room.moderation {
            let below_owner = info.target_level < ROOM_OWNER;
            let (mute, kick, ban) =
                (info.with_rights(settings.who_can_mute), info.with_rights(settings.who_can_kick), info.with_rights(settings.who_can_ban));
            info.can_be_muted = below_owner && mute;
            info.can_be_kicked = below_owner && (settings.who_can_kick == WHO_EVERYBODY || kick);
            info.can_be_banned = below_owner && ban;
        }
        info.can_trade = !peer.system_shutdown
            && match room.trade_mode {
                CONTROLLER_TRADING => trades(info.my_level) || trades(info.target_level),
                FREE_TRADING => true,
                _ => false,
            };
        info.trade_reason = if room.trade_mode != FREE_TRADING {
            TradeReason::NoTradingRoom
        } else if peer.system_shutdown {
            TradeReason::Shutdown
        } else {
            TradeReason::Ok
        };
        info
    }

    fn with_rights(&self, who: i32) -> bool {
        let rights = self.my_level == ROOM_CONTROLLER || self.my_level >= ROOM_OWNER;
        let guild_admin = self.guild_room && self.my_level >= GUILD_ADMIN;
        match who {
            WHO_GUILD_ADMINS => guild_admin,
            WHO_RIGHTS_HOLDERS => rights,
            WHO_RIGHTS_OR_GUILD_ADMINS => rights || guild_admin,
            _ => self.my_level >= ROOM_OWNER,
        }
    }

    pub fn show_give_rights(&self) -> bool {
        self.am_i_owner && self.target_level < ROOM_CONTROLLER
    }

    pub fn show_remove_rights(&self) -> bool {
        self.am_i_owner && self.target_level == ROOM_CONTROLLER
    }

    pub fn moderate_has_content(&self) -> bool {
        self.can_be_invited
            || self.can_be_kicked
            || self.can_be_banned
            || self.can_be_muted
            || self.show_give_rights()
            || self.show_remove_rights()
    }
}

fn trades(level: i32) -> bool {
    level != NOT_CONTROLLER && level != GUILD_MEMBER
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(level: i32, moderation: RoomModeration) -> RoomContext {
        RoomContext {
            room_id: 1,
            am_i_owner: level == ROOM_OWNER,
            my_level: level,
            guild_room: false,
            trade_mode: FREE_TRADING,
            moderation: Some(moderation),
        }
    }

    #[test]
    fn owners_can_moderate_peers_but_not_other_owners() {
        let settings = RoomModeration { who_can_mute: 0, who_can_kick: 1, who_can_ban: 1 };
        let info = AvatarInfo::peer(room(ROOM_OWNER, settings), Peer::default());
        assert!(info.can_be_muted && info.can_be_kicked && info.can_be_banned);
        assert!(info.show_give_rights() && !info.show_remove_rights());
        let owner = AvatarInfo::peer(room(ROOM_OWNER, settings), Peer { target_level: ROOM_OWNER, ..Peer::default() });
        assert!(!owner.can_be_kicked && !owner.can_be_muted);
    }

    #[test]
    fn kick_for_everybody_and_rights_holders() {
        let settings = RoomModeration { who_can_mute: 0, who_can_kick: 2, who_can_ban: 1 };
        let visitor = AvatarInfo::peer(room(NOT_CONTROLLER, settings), Peer::default());
        assert!(visitor.can_be_kicked && !visitor.can_be_banned && !visitor.can_be_muted);
        assert!(visitor.moderate_has_content());
        let controller = AvatarInfo::peer(room(ROOM_CONTROLLER, settings), Peer::default());
        assert!(controller.can_be_banned && !controller.can_be_muted);
        let unknown = AvatarInfo::peer(RoomContext { moderation: None, ..room(ROOM_OWNER, settings) }, Peer::default());
        assert!(!unknown.can_be_kicked);
    }

    #[test]
    fn guild_admins_moderate_only_in_guild_rooms() {
        let settings = RoomModeration { who_can_mute: 4, who_can_kick: 5, who_can_ban: 4 };
        let guild = AvatarInfo::peer(RoomContext { guild_room: true, ..room(GUILD_ADMIN, settings) }, Peer::default());
        assert!(guild.can_be_muted && guild.can_be_kicked && guild.can_be_banned);
        let plain = AvatarInfo::peer(room(GUILD_ADMIN, settings), Peer::default());
        assert!(!plain.can_be_muted && !plain.can_be_kicked);
    }

    #[test]
    fn trading_follows_the_room_trade_mode() {
        let settings = RoomModeration::default();
        let free = AvatarInfo::peer(room(NOT_CONTROLLER, settings), Peer::default());
        assert!(free.can_trade && free.trade_reason == TradeReason::Ok);
        let controller_room = RoomContext { trade_mode: CONTROLLER_TRADING, ..room(NOT_CONTROLLER, settings) };
        let visitor = AvatarInfo::peer(controller_room, Peer::default());
        assert!(!visitor.can_trade && visitor.trade_reason == TradeReason::NoTradingRoom);
        let with_target = AvatarInfo::peer(controller_room, Peer { target_level: ROOM_CONTROLLER, ..Peer::default() });
        assert!(with_target.can_trade);
        let shutdown = AvatarInfo::peer(room(NOT_CONTROLLER, settings), Peer { system_shutdown: true, ..Peer::default() });
        assert!(!shutdown.can_trade && shutdown.trade_reason == TradeReason::Shutdown);
        let none = AvatarInfo::peer(RoomContext { trade_mode: NO_TRADING, ..room(ROOM_OWNER, settings) }, Peer::default());
        assert!(!none.can_trade);
    }

    #[test]
    fn group_admins_invite_visitors_without_a_role_in_group_rooms() {
        assert!(may_invite(1, 0) && may_invite(2, 0));
        assert!(!may_invite(0, 0) && !may_invite(1, 2));
        let peer = Peer { can_be_invited: true, ..Peer::default() };
        assert!(AvatarInfo::peer(RoomContext { guild_room: true, ..RoomContext::default() }, peer).moderate_has_content());
        assert!(!AvatarInfo::peer(RoomContext::default(), peer).can_be_invited);
    }
}
