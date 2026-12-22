use assets::gamedata::Gamedata;
use proto::messages::{
    Badge, HotelClosed, MaintenanceStatus, ModerationMessage, NotificationDialog, PetLevelNotification, PetReceived, RespectNotification, RoomMessagesPosted,
    WiredTransactionFail, WiredTransactionSuccess, parse_achievement_level_up, parse_motd,
};
use proto::wire::Reader;

use crate::host::{Alert, AlertKind, AlertLink, ConfirmAction, FRANK, Notice};
use crate::content::localization::fill;
use crate::session::badges::badge_name;
use crate::modules::game_inventory::badges_view::badge_url;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

pub const PACKETS: [&str; 27] = [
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
];

pub const ROOM_ENTRY: [&str; 2] = ["RoomEntryInfo", "OpenConnection"];

const CFH_CREATED: &str = "cfh.created";
const ITEMS_ENABLED: &str = "notification.items.enabled";
const RECYCLER_FINISHED_OK: i32 = 1;
const DIAMONDS: i32 = 5;
const DIAMOND_ICON: &str = "if_icon_diamond_png";
const ROOM_MESSAGES_ICON: &str = "if_icon_temp_png";
const BUBBLE: &str = "BUBBLE";
const EVENT_PREFIX: &str = "event:";
const IMAGE_LIBRARY: &str = "${image.library.url}";

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Notify(Notification),
    Alert(Alert),
    Motd(Vec<String>),
    Enabled(bool),
    Popup(Popup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    pub title: String,
    pub message: String,
    pub image: String,
}

pub struct Incoming<'a> {
    pub gamedata: &'a Gamedata,
    pub own_id: i32,
    pub is_asset: &'a dyn Fn(&str) -> bool,
    pub reward_id: i32,
}

fn returns(text: &str) -> String {
    text.replace("\\r", "\n")
}

fn padded(value: i32) -> String {
    let text = format!("0{value}");
    text[text.len() - 2..].to_string()
}

fn simple(title: &str, subtitle: &str, message: String) -> Outcome {
    Outcome::Alert(Alert { kind: AlertKind::Simple { subtitle: subtitle.into() }, title: title.into(), summary: message })
}

fn from_frank(title: &str, message: String, notice: Notice) -> Outcome {
    let kind = AlertKind::Notice(Box::new(Notice { illustration: Some(FRANK), ..notice }));
    Outcome::Alert(Alert { kind, title: title.into(), summary: message })
}

fn link(caption: &str, url: &str) -> Option<AlertLink> {
    (!url.is_empty()).then(|| AlertLink { caption: caption.into(), url: url.into() })
}

fn alert(title: &str, message: String) -> Outcome {
    Outcome::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: message })
}

fn pet_error(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "room.error.pets.forbidden_in_hotel",
        1 => "room.error.pets.forbidden_in_flat",
        2 => "room.error.max_pets",
        3 => "room.error.pets.no_free_tiles",
        4 => "room.error.pets.selected_tile_not_free",
        5 => "room.error.max_own_pets",
        _ => return None,
    })
}

fn bot_error(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "room.error.bots.forbidden_in_hotel",
        1 => "room.error.bots.forbidden_in_flat",
        2 => "room.error.max_bots",
        3 => "room.error.bots.selected_tile_not_free",
        4 => "room.error.bots.name.not.accepted",
        _ => return None,
    })
}

impl Incoming<'_> {
    fn text(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_default()
    }

    fn with(&self, key: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.text(key), |t, (k, v)| fill(&t, k, v))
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
                Outcome::Notify(Notification::new(self.text(key), NotificationStyle::PetLevel).icon(NotificationIcon::Pet(received.pet.figure)))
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
                    from_frank("", returns(&m.message), Notice { subtitle: "${mod.alert.title}".into(), link, on_close, ..Notice::default() })
                })
            }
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
                let mut notification = Notification::new(text, NotificationStyle::Info)
                    .icon(NotificationIcon::Asset("chests_icon_successful".into()));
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

#[cfg(test)]
mod tests {
    use super::*;
    use proto::wire::Writer;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn gamedata() -> Gamedata {
        let mut g = Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: Default::default(),
            resources: Default::default(),
            pets: Default::default(),
        };
        g.texts.extend("notifications.text.petbought=A gift pet\nnotifications.text.petreceived=A pet\nnotification.new.badge=You got %badge_name%!\nbadge_name_TST1=Tester\nnotifications.text.respect.2=Now %count%\nopening.hours.closed=Open at %h%:%m%\nwired_transactions.notification.success.1=Done\nwired_transactions.notification.success.2=Reward\nwired_transactions.notification.success.2.click_to_popup=Click\nwired_transactions.notification.fail=Failed: %reason%\nwired_transactions.notification.fail.3=Cancelled\nwired_transactions.notification.trade_error=Trade error: %error%\nwired_transactions.notification.trade_error.2=Full chest");
        g.variables.extend("notification.items.enabled=true\nnotification.demo.toast={\"display\":\"BUBBLE\"}");
        g
    }

    fn handle(name: &str, f: impl FnOnce(&mut Writer)) -> Vec<Outcome> {
        let g = gamedata();
        let incoming = Incoming { gamedata: &g, own_id: 7, is_asset: &|_| false, reward_id: 4 };
        incoming.handle(name, &mut Reader::new(&body(f)))
    }

    #[test]
    fn a_new_badge_becomes_a_bubble_with_its_image() {
        let out = handle("BadgeReceived", |w| {
            w.int(1).str("TST1").int(0).int(0);
        });
        let Some(Outcome::Notify(n)) = out.first() else { panic!("{out:?}") };
        assert_eq!((n.text.as_str(), n.style), ("You got Tester!", NotificationStyle::BadgeReceived));
        assert_eq!(n.link.as_deref(), Some("inventory/open/badges"));
        assert!(matches!(&n.icon, NotificationIcon::Badge(url) if url.ends_with("TST1.png")));
    }

    #[test]
    fn respect_only_counts_for_the_own_user() {
        assert!(
            handle("RespectNotification", |w| {
                w.int(3).int(9);
            })
            .is_empty()
        );
        let out = handle("RespectNotification", |w| {
            w.int(7).int(9);
        });
        assert!(matches!(&out[1], Outcome::Notify(n) if n.text == "Now 9"));
    }

    #[test]
    fn pets_bought_as_gifts_say_so_and_show_the_pet() {
        let figure = proto::messages::PetFigure { type_id: 1, palette_id: 2, color: "FFFFFF".into(), breed_id: 0, custom_parts: Vec::new() };
        let pet = proto::messages::PetData { id: 5, name: "Biscuit".into(), figure: figure.clone(), level: 1, rarity_level: 0, room: None };
        let received = |bought_as_gift| handle("PetReceived", |w| PetReceived { bought_as_gift, pet: pet.clone() }.write(w));
        let expected = NotificationIcon::Pet(figure);
        assert!(matches!(&received(true)[0], Outcome::Notify(n) if n.text == "A gift pet" && n.icon == expected));
        assert!(matches!(&received(false)[0], Outcome::Notify(n) if n.text == "A pet" && n.style == NotificationStyle::PetLevel));
    }

    #[test]
    fn closed_hotel_hours_are_zero_padded() {
        let out = handle("InfoHotelClosed", |w| {
            w.int(8).int(5).bool(false);
        });
        assert!(matches!(&out[0], Outcome::Alert(a) if a.summary == "Open at 08:05"));
    }

    #[test]
    fn wired_transactions_notify_success_and_failure_with_their_icons() {
        let done = handle("WiredTransactionSuccess", |w| {
            w.int(1);
        });
        assert!(matches!(
            &done[0],
            Outcome::Notify(n)
                if n.text == "Done"
                    && n.link.is_none()
                    && matches!(&n.icon, NotificationIcon::Asset(icon) if icon == "chests_icon_successful")
        ));
        let reward = handle("WiredTransactionSuccess", |w| {
            w.int(2).int(1).byte(0).int(5).str("gift").bool(false);
        });
        assert!(matches!(
            &reward[0],
            Outcome::Notify(n) if n.text == "Click" && n.link.as_deref() == Some("wiredrewards/open/4")
        ));
        let fail = handle("WiredTransactionFail", |w| {
            w.int(3);
        });
        assert!(matches!(
            &fail[0],
            Outcome::Notify(n)
                if n.text == "Failed: Cancelled"
                    && matches!(&n.icon, NotificationIcon::Asset(icon) if icon == "chests_icon_rejected")
        ));
        let trade = handle("WiredTradeTransactionNotification", |w| {
            w.int(2);
        });
        assert!(matches!(
            &trade[0],
            Outcome::Notify(n)
                if n.text == "Trade error: Full chest"
                    && matches!(&n.icon, NotificationIcon::Asset(icon) if icon == "chests_icon_trading_error")
        ));
    }

    #[test]
    fn dialogs_follow_their_display_setting() {
        let toast = handle("NotificationDialog", |w| {
            w.str("demo.toast").int(1).str("message").str("hello");
        });
        assert!(
            matches!(&toast[0], Outcome::Notify(n) if n.text == "hello" && matches!(&n.icon, NotificationIcon::Url(u) if u.ends_with("notifications/demo_toast.png")))
        );
        let popup = handle("NotificationDialog", |w| {
            w.str("demo.popup").int(1).str("message").str("a\\rb");
        });
        assert!(matches!(&popup[0], Outcome::Popup(p) if p.message == "a\nb"));
        let cfh = handle("NotificationDialog", |w| {
            w.str("cfh.created").int(2).str("message").str("thanks").str("linkUrl").str("/help");
        });
        assert!(matches!(&cfh[0], Outcome::Alert(a) if a.title == "${help.cfh.sent.title}" && a.summary == "thanks"));
        let Outcome::Alert(Alert { kind: AlertKind::Notice(notice), .. }) = &cfh[0] else { panic!("the reply is not a notice: {cfh:?}") };
        assert_eq!((notice.illustration, notice.link.as_ref().map(|link| link.url.as_str())), (Some(FRANK), Some("/help")));
    }
}
