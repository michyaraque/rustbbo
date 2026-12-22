mod errors;
mod outcomes;
mod rewards;
#[cfg(test)]
mod tests;

use assets::gamedata::Gamedata;
use errors::{bot_error, pet_error};
use outcomes::{alert, from_frank, link, padded, returns, simple};
use proto::messages::{
    Badge, BanInfo, HotelClosed, MaintenanceStatus, ModerationMessage, NotificationDialog, PetLevelNotification, PetReceived,
    ProductClaimResult, RespectNotification, RoomMessagesPosted, TreasureHuntProgress, TreasureHuntRefusal, TreasureHuntWinner,
    WiredTransactionFail, WiredTransactionSuccess, parse_achievement_level_up, parse_motd, parse_style_change,
};
use proto::wire::Reader;

use crate::content::localization::{fill, locale_time};
use crate::host::{ConfirmAction, Notice};
use crate::modules::game_inventory::badges_view::badge_url;
use crate::session::badges::badge_name;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
pub use outcomes::{Outcome, Popup};

pub const PACKETS: [&str; 34] = [
    "MOTDNotification",
    "Broadcast",
    "NotificationDialog",
    "AchievementNotification",
    "BadgeReceived",
    "RespectNotification",
    "RecyclerFinished",
    "InfoFeedEnable",
    "ModeratorCaution",
    "Moderator",
    "UserBanned",
    "BanInfo",
    "MaintenanceStatus",
    "InfoHotelClosing",
    "InfoHotelClosed",
    "LoginFailedHotelClosed",
    "RoomMessageNotification",
    "ActivityPointNotification",
    "PetRespectFailed",
    "PetPlacingError",
    "BotError",
    "PetReceived",
    "PetLevelNotification",
    "RoomEntryInfo",
    "OpenConnection",
    "WiredTransactionSuccess",
    "WiredTransactionFail",
    "WiredTradeTransactionNotification",
    "TreasureHuntUpdate",
    "TreasureHuntFail",
    "TreasureHuntFirstWinner",
    "NftEmeraldConvertResult",
    "UserPurchasableChatStyleChanged",
    "ClaimProductResult",
];

pub const ROOM_ENTRY: [&str; 2] = ["RoomEntryInfo", "OpenConnection"];
const CFH_CREATED: &str = "cfh.created";
const ITEMS_ENABLED: &str = "notification.items.enabled";
const RECYCLER_FINISHED_OK: i32 = 1;
const DIAMONDS: i32 = 5;
const DIAMOND_ICON: &str = "if_icon_diamond_png";
const ROOM_MESSAGES_ICON: &str = "if_icon_temp_png";
const BUBBLE: &str = "BUBBLE";
const NO_EXPIRY: i32 = -1;
const EXPIRY_DATE: &str = "{expiryDate}";
const EVENT_PREFIX: &str = "event:";
const IMAGE_LIBRARY: &str = "${image.library.url}";

pub struct Incoming<'a> {
    pub gamedata: &'a Gamedata,
    pub own_id: i32,
    pub is_asset: &'a dyn Fn(&str) -> bool,
    pub chat_preview: &'a dyn Fn(i32) -> Option<String>,
    pub reward_id: i32,
}

impl Incoming<'_> {
    fn text(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_default()
    }

    fn with(&self, key: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.text(key), |t, (k, v)| fill(&t, k, v))
    }

    fn after(&self, seconds: i32) -> String {
        locale_time(platform::clock::unix_millis() + i64::from(seconds) * 1000, &jiff::tz::TimeZone::system())
    }

    fn ban_text(&self, ban: &BanInfo, until: &str) -> String {
        if !ban.localized_reason.is_empty() {
            return ban.localized_reason.replacen(EXPIRY_DATE, until, 1);
        }
        let (when, why) = (self.text("login.banned.until"), self.text("login.banned.reason"));
        format!("<b>{when}</b><br>{until}<br><b>{why}</b><br>{}", ban.reason)
    }

    fn flag(&self, key: &str) -> bool {
        self.gamedata.variables.get(key).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
    }

    pub fn handle(&self, name: &str, r: &mut Reader) -> Vec<Outcome> {
        let items = self.flag(ITEMS_ENABLED);
        let outcome = match name {
            "MOTDNotification" => parse_motd(r).ok().filter(|m| !m.is_empty() && items).map(Outcome::Motd),
            "Broadcast" => r.string().ok().map(|t| from_frank("${notifications.broadcast.title}", returns(&t), Notice::default())),
            "NotificationDialog" => NotificationDialog::parse(r).ok().map(|d| self.dialog(&d)),
            "AchievementNotification" => parse_achievement_level_up(r).ok().map(|up| {
                let name = badge_name(|k| self.gamedata.texts.get(k), &up.badge.code);
                let text = self.with("notification.new.achievement", &[("achievement_name", &name)]);
                Outcome::Notify(
                    Notification::new(text, NotificationStyle::Achievement)
                        .icon(NotificationIcon::Badge(badge_url(&up.badge.code)))
                        .link(format!("questengine/achievements/{}", up.category)),
                )
            }),
            "BadgeReceived" => Badge::parse(r).ok().map(|b| {
                let name = badge_name(|k| self.gamedata.texts.get(k), &b.code);
                let text = self.with("notification.new.badge", &[("badge_name", &name)]);
                Outcome::Notify(
                    Notification::new(text, NotificationStyle::BadgeReceived)
                        .icon(NotificationIcon::Badge(badge_url(&b.code)))
                        .link("inventory/open/badges"),
                )
            }),
            "PetReceived" => PetReceived::parse(r).ok().map(|received| {
                let key = if received.bought_as_gift { "notifications.text.petbought" } else { "notifications.text.petreceived" };
                Outcome::Notify(
                    Notification::new(self.text(key), NotificationStyle::PetLevel).icon(NotificationIcon::Pet(received.pet.figure)),
                )
            }),
            "PetLevelNotification" => PetLevelNotification::parse(r).ok().map(|up| {
                let text = self.with("notifications.text.petlevel", &[("pet_name", &up.name), ("level", &up.level.to_string())]);
                Outcome::Notify(Notification::new(text, NotificationStyle::PetLevel).icon(NotificationIcon::Pet(up.figure)))
            }),
            "RespectNotification" => {
                let Ok(n) = RespectNotification::parse(r) else { return Vec::new() };
                if n.user_id != self.own_id {
                    return Vec::new();
                }
                let total = n.respect_total.to_string();
                return [self.text("notifications.text.respect.1"), self.with("notifications.text.respect.2", &[("count", &total)])]
                    .into_iter()
                    .map(|t| Outcome::Notify(Notification::new(t, NotificationStyle::Respect)))
                    .collect();
            }
            "RecyclerFinished" => r.int().ok().filter(|s| *s == RECYCLER_FINISHED_OK).map(|_| {
                Outcome::Notify(Notification::new(self.text("notifications.text.recycle.ok"), NotificationStyle::RecyclerFinished))
            }),
            "InfoFeedEnable" => r.bool().ok().map(Outcome::Enabled),
            "ModeratorCaution" | "Moderator" | "UserBanned" => {
                let notice = if name == "UserBanned" {
                    r.string().ok().map(|message| ModerationMessage { message, url: String::new() })
                } else {
                    ModerationMessage::parse(r).ok()
                };
                let on_close = (name != "Moderator").then_some(ConfirmAction::ModerationNoticeClosed);
                notice.filter(|_| items || name == "UserBanned").map(|m| {
                    let link = link("${mod.alert.link}", &m.url);
                    from_frank(
                        "",
                        returns(&m.message),
                        Notice { subtitle: "${mod.alert.title}".into(), link, on_close, ..Notice::default() },
                    )
                })
            }
            "BanInfo" => BanInfo::parse(r).ok().map(|ban| {
                let until = if ban.expires_in_seconds > NO_EXPIRY { self.after(ban.expires_in_seconds) } else { String::new() };
                simple("", "", self.ban_text(&ban, &until))
            }),
            "MaintenanceStatus" => MaintenanceStatus::parse(r).ok().map(|m| {
                let text = self.with("maintenance.shutdown", &[("m", &m.minutes_until.to_string()), ("d", &m.duration.to_string())]);
                simple("", "${opening.hours.title}", text)
            }),
            "InfoHotelClosing" => {
                r.int().ok().map(|m| simple("", "${opening.hours.title}", self.with("opening.hours.shutdown", &[("m", &m.to_string())])))
            }
            "InfoHotelClosed" | "LoginFailedHotelClosed" => HotelClosed::parse(r, name == "InfoHotelClosed").ok().map(|c| {
                let key = if c.thrown_out { "opening.hours.disconnected" } else { "opening.hours.closed" };
                alert("${opening.hours.title}", self.with(key, &[("h", &padded(c.open_hour)), ("m", &padded(c.open_minute))]))
            }),
            "RoomMessageNotification" => RoomMessagesPosted::parse(r).ok().map(|p| {
                let text = self.with(
                    "notifications.text.room.messages.posted",
                    &[("room_name", &p.room_name), ("messages_count", &p.count.to_string())],
                );
                Outcome::Notify(
                    Notification::new(text, NotificationStyle::RoomMessagesPosted).icon(NotificationIcon::Asset(ROOM_MESSAGES_ICON.into())),
                )
            }),
            "ActivityPointNotification" => {
                let (Ok(_), Ok(change), Ok(kind)) = (r.int(), r.int(), r.int()) else { return Vec::new() };
                (change > 0 && kind == DIAMONDS).then(|| {
                    let text = self.with("notifications.text.loyalty.received", &[("amount", &change.to_string())]);
                    Outcome::Notify(Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset(DIAMOND_ICON.into())))
                })
            }
            "PetRespectFailed" => {
                let (Ok(required), Ok(age)) = (r.int(), r.int()) else { return Vec::new() };
                let text = self
                    .with("room.error.pets.respectfailed", &[("required_age", &required.to_string()), ("avatar_age", &age.to_string())]);
                Some(alert("${error.title}", text))
            }
            "PetPlacingError" => r.int().ok().and_then(pet_error).map(|key| alert("${error.title}", format!("${{{key}}}"))),
            "BotError" => r.int().ok().and_then(bot_error).map(|key| alert("${error.title}", format!("${{{key}}}"))),
            "WiredTransactionSuccess" => WiredTransactionSuccess::parse(r).ok().map(|success| {
                let mut key = format!("wired_transactions.notification.success.{}", success.success_type);
                if success.reward_contents.is_some() && !success.open_by_default {
                    key.push_str(".click_to_popup");
                }
                let text = self
                    .gamedata
                    .texts
                    .get(&key)
                    .or_else(|| self.gamedata.texts.get("wired_transactions.notification.success"))
                    .unwrap_or_default();
                let mut notification =
                    Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset("chests_icon_successful".into()));
                if success.reward_contents.is_some() {
                    notification = notification.link(format!("wiredrewards/open/{}", self.reward_id));
                }
                Outcome::Notify(notification)
            }),
            "WiredTransactionFail" => WiredTransactionFail::parse(r).ok().map(|fail| {
                let reason = self.text(&format!("wired_transactions.notification.fail.{}", fail.failure_type));
                let text = self.with("wired_transactions.notification.fail", &[("reason", &reason)]);
                Outcome::Notify(
                    Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset("chests_icon_rejected".into())),
                )
            }),
            "WiredTradeTransactionNotification" => r.int().ok().map(|id| {
                let error = self.text(&format!("wired_transactions.notification.trade_error.{id}"));
                let text = self.with("wired_transactions.notification.trade_error", &[("error", &error)]);
                Outcome::Notify(
                    Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset("chests_icon_trading_error".into())),
                )
            }),
            "TreasureHuntUpdate" => TreasureHuntProgress::parse(r).ok().map(|progress| Outcome::Notify(self.hunt_progress(&progress))),
            "TreasureHuntFail" => TreasureHuntRefusal::parse(r).ok().map(|refusal| {
                let (level, paying) = (refusal.level.to_string(), refusal.paying_level.to_string());
                Outcome::Notify(self.hunt("treasure_hunt.level_fail.desc", &[("level", &level), ("level_paying", &paying)]))
            }),
            "TreasureHuntFirstWinner" => TreasureHuntWinner::parse(r).ok().map(|winner| {
                let params = [("user_name", winner.name.as_str()), ("hunt_name", &self.hunt_name(&winner.hunt))];
                Outcome::Notify(self.hunt("treasure_hunt.winner.desc", &params).icon(NotificationIcon::Head(winner.figure)))
            }),
            "NftEmeraldConvertResult" => {
                let (Ok(_), Ok(result)) = (r.int(), r.short()) else { return Vec::new() };
                self.emerald(result).map(Outcome::Notify)
            }
            "UserPurchasableChatStyleChanged" => parse_style_change(r).ok().map(|(added, id)| Outcome::Notify(self.chat_style(added, id))),
            "ClaimProductResult" => ProductClaimResult::parse(r).ok().map(|result| Outcome::Notify(self.claim(&result))),
            _ => None,
        };
        outcome.into_iter().collect()
    }

    pub fn disclaimer(&self) -> Notification {
        let text = self.gamedata.texts.get("mod.chatdisclaimer").unwrap_or_else(|| "NA".into());
        Notification::new(text, NotificationStyle::Info)
    }

    fn part(&self, dialog: &NotificationDialog, params: &[(String, String)], key: &str, required: bool) -> Option<String> {
        if let Some((_, v)) = params.iter().find(|(k, _)| k == key) {
            return Some(v.clone());
        }
        let text_key = format!("notification.{}.{key}", dialog.kind);
        let text = self.gamedata.texts.get(&text_key);
        if text.is_none() && !required {
            return None;
        }
        Some(params.iter().fold(text.unwrap_or(text_key), |t, (k, v)| fill(&t, k, v)))
    }

    pub fn dialog(&self, dialog: &NotificationDialog) -> Outcome {
        if dialog.kind == CFH_CREATED {
            let link = link("${help.main.faq.link.text}", dialog.get("linkUrl").unwrap_or_default());
            let message = returns(dialog.get("message").unwrap_or_default());
            return from_frank("${help.cfh.sent.title}", message, Notice { link, ..Notice::default() });
        }
        let mut params = dialog.parameters.clone();
        let config = self.gamedata.variables.get(&format!("notification.{}", dialog.kind));
        if let Some(serde_json::Value::Object(map)) = config.and_then(|c| serde_json::from_str(&c).ok()) {
            for (k, v) in map {
                let value = v.as_str().map_or_else(|| v.to_string(), str::to_string);
                match params.iter_mut().find(|(key, _)| *key == k) {
                    Some(entry) => entry.1 = value,
                    None => params.push((k, value)),
                }
            }
        }
        let image = params
            .iter()
            .find(|(k, _)| k == "image")
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| format!("{IMAGE_LIBRARY}notifications/{}.png", dialog.kind.replace('.', "_")));
        let display = params.iter().find(|(k, _)| k == "display").map(|(_, v)| v.as_str());
        if display != Some(BUBBLE) {
            let title = self.part(dialog, &params, "title", true).unwrap_or_default();
            let message = returns(&self.part(dialog, &params, "message", true).unwrap_or_default());
            return Outcome::Popup(Popup { title, message, image });
        }
        let message = self.part(dialog, &params, "message", true).unwrap_or_default();
        let link = self.part(dialog, &params, "linkUrl", false);
        let icon = if !image.contains(IMAGE_LIBRARY) && (self.is_asset)(&image) {
            NotificationIcon::Asset(image)
        } else {
            NotificationIcon::Url(image)
        };
        let mut notification = Notification::new(message, NotificationStyle::Info).icon(icon);
        if let Some(link) = link {
            notification = notification.link(link.strip_prefix(EVENT_PREFIX).map_or(link.clone(), str::to_string));
        }
        Outcome::Notify(notification)
    }
}
