use proto::wire::Writer;

use super::rewards::EMERALD_ELSEWHERE_TEXT;
use super::*;
use crate::host::{Alert, AlertKind, FRANK};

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
    g.texts.extend("notifications.text.petbought=A gift pet\nnotifications.text.petreceived=A pet\nnotification.new.badge=You got %badge_name%!\nbadge_name_TST1=Tester\nnotifications.text.respect.2=Now %count%\nopening.hours.closed=Open at %h%:%m%\nwired_transactions.notification.success.1=Done\nwired_transactions.notification.success.2=Reward\nwired_transactions.notification.success.2.click_to_popup=Click\nwired_transactions.notification.fail=Failed: %reason%\nwired_transactions.notification.fail.3=Cancelled\nwired_transactions.notification.trade_error=Trade error: %error%\nwired_transactions.notification.trade_error.2=Full chest\ntreasure_hunt.maze.name=The maze\ntreasure_hunt.won.desc=Won %hunt_name%\ntreasure_hunt.progress.desc=%current%/%total% of %hunt_name%\ntreasure_hunt.level_fail.desc=%level% or %level_paying%\ntreasure_hunt.winner.desc=%user_name% won %hunt_name%\nnotification.nft.emerald_convert_failed=No emeralds\nnotification.chatstyles.added=New bubble\nclaim_product.name.lamp=Lamp\nclaim_product.result.1=%claim_name% again");
    g.variables.extend("notification.items.enabled=true\nnotification.demo.toast={\"display\":\"BUBBLE\"}");
    g
}

fn handle(name: &str, f: impl FnOnce(&mut Writer)) -> Vec<Outcome> {
    let g = gamedata();
    let incoming =
        Incoming { gamedata: &g, own_id: 7, is_asset: &|_| false, chat_preview: &|id| Some(format!("preview_{id}")), reward_id: 4 };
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

fn notified(name: &str, f: impl FnOnce(&mut Writer)) -> Option<Notification> {
    handle(name, f).into_iter().find_map(|outcome| match outcome {
        Outcome::Notify(notification) => Some(notification),
        _ => None,
    })
}

#[test]
fn treasure_hunts_tell_their_progress_and_their_winner() {
    let progress = |completed: bool| {
        notified("TreasureHuntUpdate", |w| {
            w.str("maze").int(2).int(5).bool(completed);
        })
    };
    assert_eq!(progress(false).map(|n| (n.text, n.style)), Some(("2/5 of The maze".into(), NotificationStyle::TreasureHunt)));
    assert_eq!(progress(true).map(|n| n.text).as_deref(), Some("Won The maze"));
    let refused = notified("TreasureHuntFail", |w| {
        w.str("maze").int(3).int(1);
    });
    assert_eq!(refused.map(|n| n.text).as_deref(), Some("3 or 1"));
    let winner = notified("TreasureHuntFirstWinner", |w| {
        w.str("other").int(9).str("Tester").str("hd-180-1").str("M");
    });
    let expected = Some(("Tester won other".into(), NotificationIcon::Head("hd-180-1".into())));
    assert_eq!(winner.map(|n| (n.text, n.icon)), expected);
}

#[test]
fn emeralds_chat_styles_and_claims_are_told() {
    let emerald = |result: i16| {
        notified("NftEmeraldConvertResult", |w| {
            w.int(1).short(result);
        })
    };
    assert_eq!(emerald(0), None);
    assert_eq!(emerald(5).map(|n| n.text).as_deref(), Some(EMERALD_ELSEWHERE_TEXT));
    assert_eq!(emerald(3).map(|n| n.text).as_deref(), Some("No emeralds"));
    let style = notified("UserPurchasableChatStyleChanged", |w| {
        w.bool(true).int(7);
    });
    assert_eq!(style.map(|n| (n.text, n.icon)), Some(("New bubble".into(), NotificationIcon::Asset("preview_7".into()))));
    let claim = notified("ClaimProductResult", |w| {
        w.str("lamp").int(1);
    });
    assert_eq!(claim.map(|n| n.text).as_deref(), Some("Lamp again"));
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
