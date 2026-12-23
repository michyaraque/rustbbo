use plugins::api::NotificationKind;
use plugins::events::{AlertSource, Event, EventKind, HotelAlert, ModeratorAlert};
use proto::messages::{parse_motd, write_motd};
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::host::State;
use crate::session::notification::NotificationStyle;

const fn said_by_moderator(name: &'static str, read: fn(&State, &[u8]) -> Option<Event>) -> Translation {
    Translation { name, kind: EventKind::ModeratorAlert, read, write: |_, _| None }
}

pub const RECEIVED: &[Translation] = &[
    Translation { name: "Broadcast", kind: EventKind::HotelAlert, read: read_broadcast, write: write_broadcast },
    said_by_moderator("Moderator", |_, body| read_moderator(false, body)),
    said_by_moderator("ModeratorCaution", |_, body| read_moderator(true, body)),
    Translation { name: "MOTDNotification", kind: EventKind::HotelAlert, read: read_message_of_the_day, write: write_message_of_the_day },
];

fn read_broadcast(_: &State, body: &[u8]) -> Option<Event> {
    Some(HotelAlert::new(AlertSource::Hotel, Reader::new(body).string().ok()?).into())
}

fn read_moderator(is_warning: bool, body: &[u8]) -> Option<Event> {
    Some(ModeratorAlert::new(is_warning, Reader::new(body).string().ok()?).into())
}

fn write_broadcast(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::HotelAlert(alert) = event else { return None };
    let mut r = Reader::new(body);
    r.str().ok()?;
    let rest = r.rest();
    Some(body_of(|w| {
        w.str(&alert.text).raw(rest);
    }))
}

fn read_message_of_the_day(_: &State, body: &[u8]) -> Option<Event> {
    let messages = parse_motd(&mut Reader::new(body)).ok().filter(|messages| !messages.is_empty())?;
    Some(HotelAlert::new(AlertSource::MessageOfTheDay, messages.join("\n")).into())
}

fn write_message_of_the_day(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::HotelAlert(alert) = event else { return None };
    Some(body_of(|w| write_motd(w, &[&alert.text])))
}

pub fn kind(style: NotificationStyle) -> NotificationKind {
    match style {
        NotificationStyle::Info => NotificationKind::Info,
        NotificationStyle::Achievement => NotificationKind::Achievement,
        NotificationStyle::BadgeReceived => NotificationKind::BadgeReceived,
        NotificationStyle::Respect => NotificationKind::Respect,
        NotificationStyle::RecyclerFinished => NotificationKind::RecyclerFinished,
        NotificationStyle::PetLevel => NotificationKind::PetLevel,
        NotificationStyle::RoomMessagesPosted => NotificationKind::RoomMessagesPosted,
        NotificationStyle::SoundMachine => NotificationKind::SoundMachine,
        NotificationStyle::Wired => NotificationKind::Wired,
        NotificationStyle::HabbiconReceived => NotificationKind::ChatIconReceived,
        NotificationStyle::Earning => NotificationKind::Earning,
        NotificationStyle::FriendOnline => NotificationKind::FriendOnline,
        NotificationStyle::TreasureHunt => NotificationKind::TreasureHunt,
        NotificationStyle::NftOpening => NotificationKind::CollectibleOpening,
        NotificationStyle::Limited => NotificationKind::Limited,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_alert_keeps_what_comes_after_its_text() {
        let body = |text: &str| {
            body_of(|w| {
                w.str(text).str("link");
            })
        };
        let changed = HotelAlert::new(AlertSource::Hotel, "adios".into());
        assert_eq!(write_broadcast(&body("hola"), &changed.into()), Some(body("adios")));
    }
}
