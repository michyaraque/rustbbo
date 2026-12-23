use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BlockListInit, BlockUpdate, FigureUpdate, GetIgnoredUsers, IgnoreResult, NameCheck, NameResult, PERK_CITIZEN, PerkAllowances, UserNameChanged, UserObject,
    parse_account_preferences, parse_block_list, parse_ignored_users, parse_style_change, parse_style_ids,
};
use proto::messages::HotelAvailability;
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event, Me};
use crate::session::hotel::Newcomer;
use crate::session::notification::{Notification, NotificationStyle};

const MAX_FONT_MODE: i32 = 4;

const NO_CLUB: i32 = 0;
const VIP: i32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Rights {
    club_level: i32,
    security_level: i32,
    ambassador: bool,
}

impl Rights {
    fn from_wire(club: i32, security_level: i32, ambassador: bool) -> Self {
        Self { club_level: if club != NO_CLUB { VIP } else { NO_CLUB }, security_level, ambassador }
    }
}

const RESPECT_FAILED: [i32; 2] = [4, 5];
const SAFETY_LOCKED: i32 = 0;

#[derive(Default)]
pub struct Session {
    rights: Rights,
}

impl ModuleDef<Client> for Session {
    const MANIFEST: Manifest = Manifest::new("game_session").describe("The logged in user").autoload(15).packets(&[
        "UserObject",
        "UserRights",
        "FigureUpdate",
        "AccountPreferences",
        "UserNftChatStyles",
        "UserPurchasableChatStyles",
        "UserPurchasableChatStyleChanged",
        "IgnoredUsers",
        "IgnoreResult",
        "BlockList",
        "BlockUserUpdate",
        "UserNameChanged",
        "PetRespectFailed",
        "CustomUserNotification",
        "AvailabilityStatus",
        "NoobnessLevel",
        "PerkAllowances",
        "IsFirstLoginOfDay",
        "ChangeUserNameResult",
        "AccountSafetyLockStatusChange",
        "InClientLink",
    ]);
}

impl Module<Client> for Session {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } = event {
            ctx.state.social.group_badges.clear();
            ctx.state.social.group_badge_assets.clear();
        }
        if let Event::Authenticated { .. } = event {
            ctx.state.social.ignored.clear();
            ctx.post(&GetIgnoredUsers);
            ctx.state.social.blocked.clear();
            ctx.post(&BlockListInit);
        }
        if let Event::Authenticated { .. } | Event::CollectiblesReloaded = event {
            ctx.send("GetUserNftChatStyles", |_| {});
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserObject" => {
                if let Ok(u) = UserObject::parse(r) {
                    log::info!("logged in as {} ({})", u.name, u.id);
                    let Rights { club_level, security_level, ambassador } = self.rights;
                    ctx.state.me = Some(Me {
                        id: u.id,
                        name: u.name,
                        figure: u.figure,
                        gender: u.sex.to_uppercase(),
                        club_level,
                        security_level,
                        ambassador,
                        motto: u.motto,
                        real_name: u.real_name,
                        respect_left: u.respect_left,
                        respect_replenishes_left: u.respect_replenishes_left,
                        max_respect_per_day: u.max_respect_per_day,
                        name_change_allowed: u.name_change_allowed,
                        account_safety_locked: u.account_safety_locked,
                        pet_respect_left: u.pet_respect_left,
                    });
                }
            }
            "InClientLink" => {
                if let Some(link) = r.string().ok().filter(|link| !link.is_empty()) {
                    ctx.emit(Event::ClientLink(link));
                }
            }
            "PetRespectFailed" => {
                if let Some(me) = ctx.state.me.as_mut() {
                    me.pet_respect_left += 1;
                }
            }
            "AvailabilityStatus" => {
                if let Ok(availability) = HotelAvailability::parse(r) {
                    ctx.state.hotel.availability = availability;
                }
            }
            "NoobnessLevel" => {
                if let Ok(level) = r.int() {
                    ctx.state.hotel.newcomer = Newcomer::from_level(level);
                }
            }
            "PerkAllowances" => {
                if let Ok(perks) = PerkAllowances::parse(r) {
                    ctx.state.hotel.citizen = perks.is_allowed(PERK_CITIZEN);
                }
            }
            "IsFirstLoginOfDay" => {
                if let Ok(first) = r.bool() {
                    ctx.state.hotel.first_login_of_day = first;
                }
            }
            "CustomUserNotification" => {
                if let (Ok(code), Some(me)) = (r.int(), ctx.state.me.as_mut())
                    && RESPECT_FAILED.contains(&code)
                {
                    me.respect_left += 1;
                }
            }
            "UserRights" => {
                if let (Ok(club), Ok(security), Ok(ambassador)) = (r.int(), r.int(), r.bool()) {
                    self.rights = Rights::from_wire(club, security, ambassador);
                    if let Some(me) = ctx.state.me.as_mut() {
                        (me.club_level, me.security_level, me.ambassador) = (self.rights.club_level, security, ambassador);
                    }
                }
            }
            "FigureUpdate" => {
                if let (Ok(update), Some(me)) = (FigureUpdate::parse(r), ctx.state.me.as_mut()) {
                    (me.figure, me.gender) = (update.figure, update.gender);
                }
            }
            "AccountPreferences" => {
                if let Ok(p) = parse_account_preferences(r) {
                    ctx.state.chat_style.preferred = p.chat_style;
                    ctx.state.chat_style.font_mode = p.chat_size.clamp(0, MAX_FONT_MODE);
                }
            }
            "IgnoredUsers" => {
                if let Ok(ids) = parse_ignored_users(r) {
                    ctx.state.social.ignored = ids;
                }
            }
            "IgnoreResult" => {
                if let Ok(result) = IgnoreResult::parse(r) {
                    result.apply(&mut ctx.state.social.ignored);
                }
            }
            "BlockList" => {
                if let Ok(ids) = parse_block_list(r) {
                    ctx.state.social.blocked = ids.into_iter().collect();
                }
            }
            "BlockUserUpdate" => match BlockUpdate::parse(r) {
                Ok(BlockUpdate::Blocked(id)) => {
                    ctx.state.social.blocked.insert(id);
                    ctx.emit(Event::Notify(Notification::new("${notification.blocked_player}", NotificationStyle::Info)));
                }
                Ok(BlockUpdate::Unblocked(id)) => {
                    ctx.state.social.blocked.remove(&id);
                    ctx.emit(Event::Notify(Notification::new("${notification.unblocked_player}", NotificationStyle::Info)));
                }
                _ => {}
            },
            "UserNameChanged" => {
                if let (Ok(changed), Some(me)) = (UserNameChanged::parse(r), ctx.state.me.as_mut())
                    && changed.web_id == me.id
                {
                    me.name = changed.new_name;
                }
            }
            "ChangeUserNameResult" => {
                if let (Ok(check), Some(me)) = (NameCheck::parse(r), ctx.state.me.as_mut())
                    && check.result == NameResult::Ok
                {
                    me.name = check.name;
                    me.name_change_allowed = false;
                }
            }
            "AccountSafetyLockStatusChange" => {
                if let (Ok(status), Some(me)) = (r.int(), ctx.state.me.as_mut()) {
                    me.account_safety_locked = status == SAFETY_LOCKED;
                }
            }
            "UserNftChatStyles" => ctx.state.chat_style.nft = parse_style_ids(r).unwrap_or_default(),
            "UserPurchasableChatStyles" => ctx.state.chat_style.purchasable = parse_style_ids(r).unwrap_or_default(),
            "UserPurchasableChatStyleChanged" => {
                if let Ok((added, id)) = parse_style_change(r) {
                    let list = &mut ctx.state.chat_style.purchasable;
                    list.retain(|&s| s != id);
                    if added {
                        list.push(id);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hotel_status_follows_its_packets() {
        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |m| {
            m.register::<Session>();
        });
        engine.modules.load(&mut engine.state, "game_session").unwrap();
        engine.modules.packet(&mut engine.state, "AvailabilityStatus", &[1, 1, 1]);
        engine.modules.packet(&mut engine.state, "NoobnessLevel", &i32::to_be_bytes(0));
        engine.modules.packet(&mut engine.state, "IsFirstLoginOfDay", &[1]);
        let hotel = engine.state.hotel;
        assert!(hotel.availability.open && hotel.availability.shutting_down && hotel.first_login_of_day);
        assert_eq!(hotel.newcomer, Newcomer::OldIdentity);
    }

    #[test]
    fn buying_respects_refills_the_daily_amount_and_a_failed_one_comes_back() {
        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |m| {
            m.register::<Session>();
        });
        engine.modules.load(&mut engine.state, "game_session").unwrap();
        engine.state.me = Some(Me { respect_left: 0, respect_replenishes_left: 1, max_respect_per_day: 3, ..Me::default() });
        engine.state.me.as_mut().unwrap().replenish_respect();
        let left = |engine: &crate::engine::Engine| engine.state.me.as_ref().map(|m| (m.respect_left, m.respect_replenishes_left));
        assert_eq!(left(&engine), Some((3, 0)));
        for code in [4, 5, 2] {
            engine.modules.packet(&mut engine.state, "CustomUserNotification", &i32::to_be_bytes(code));
        }
        assert_eq!(left(&engine), Some((5, 0)));
    }

    #[test]
    fn any_club_level_counts_as_vip_like_the_session_data() {
        assert_eq!(Rights::from_wire(1, 0, false).club_level, VIP);
        assert_eq!(Rights::from_wire(2, 5, true), Rights { club_level: VIP, security_level: 5, ambassador: true });
        assert_eq!(Rights::from_wire(0, 0, false).club_level, NO_CLUB);
    }
}
