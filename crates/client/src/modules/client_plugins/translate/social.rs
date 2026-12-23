use plugins::api::FriendRequest;
use plugins::events::{Event, EventKind, ForumOpened, Invitation, PrivateMessage};
use proto::messages::{self, ConsoleMessage, MessageContent, RoomInvite};
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::host::State;

pub const RECEIVED: &[Translation] = &[
    Translation::told("NewFriendRequest", EventKind::FriendRequest, read_request),
    Translation { name: "NewConsole", kind: EventKind::PrivateMessage, read: read_message, write: write_message },
    Translation { name: "RoomInvite", kind: EventKind::Invitation, read: read_invitation, write: write_invitation },
];

pub const SENT: &[Translation] = &[
    Translation { name: "SendMsg", kind: EventKind::SendPrivateMessage, read: read_sent, write: write_sent },
    Translation::told("GetForumStats", EventKind::ForumOpened, read_forum),
];

fn friend_name(state: &State, id: i32) -> String {
    state.friends.get(&id).map(|friend| friend.name.clone()).unwrap_or_default()
}

fn read_request(_: &State, body: &[u8]) -> Option<Event> {
    let request = messages::FriendRequest::parse(&mut Reader::new(body)).ok()?;
    Some(FriendRequest { id: request.requester_id(), name: request.requester_name }.into())
}

/// Your own messages come back once they are delivered: those are not new.
fn read_message(_: &State, body: &[u8]) -> Option<Event> {
    let message = ConsoleMessage::parse(&mut Reader::new(body)).ok().filter(|message| message.confirmation_id == 0)?;
    let MessageContent::Text(text) = message.content else { return None };
    Some(Event::PrivateMessage(PrivateMessage::new(message.chat_id, message.sender_id, message.sender_name, text)))
}

fn write_message(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::PrivateMessage(changed) = event else { return None };
    let message = ConsoleMessage::parse(&mut Reader::new(body)).ok()?;
    let message = ConsoleMessage { content: MessageContent::Text(changed.text.clone()), ..message };
    Some(body_of(|w| message.write(w)))
}

fn read_sent(state: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    let (chat, text) = (r.int().ok()?, r.string().ok()?);
    let me = state.me.as_ref()?;
    Some(Event::SendPrivateMessage(PrivateMessage::new(chat, me.id, me.name.clone(), text)))
}

fn write_sent(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::SendPrivateMessage(changed) = event else { return None };
    let mut r = Reader::new(body);
    let chat = r.int().ok()?;
    r.str().ok()?;
    let rest = r.rest();
    Some(body_of(|w| {
        w.int(chat).str(&changed.text).raw(rest);
    }))
}

fn read_invitation(state: &State, body: &[u8]) -> Option<Event> {
    let invite = RoomInvite::parse(&mut Reader::new(body)).ok()?;
    Some(Invitation::new(invite.sender_id, friend_name(state, invite.sender_id), invite.text).into())
}

fn write_invitation(_: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::Invitation(invitation) = event else { return None };
    Some(body_of(|w| RoomInvite { sender_id: invitation.id, text: invitation.text.clone() }.write(w)))
}

fn read_forum(_: &State, body: &[u8]) -> Option<Event> {
    Some(ForumOpened { group: Reader::new(body).int().ok()? }.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_message_changes_and_keeps_who_wrote_it() {
        let message = |text: &str| ConsoleMessage {
            chat_id: 4,
            content: MessageContent::Text(text.into()),
            seconds_since_sent: 0,
            message_id: "a1".into(),
            confirmation_id: 0,
            sender_id: 4,
            sender_name: "Pip".into(),
            sender_figure: "hd-180-1".into(),
        };
        let sent = body_of(|w| message("hola").write(w));
        let changed = PrivateMessage::new(4, 4, "Pip".into(), "adios".into());
        assert_eq!(write_message(&sent, &Event::PrivateMessage(changed)), Some(body_of(|w| message("adios").write(w))));
    }

    #[test]
    fn what_you_send_keeps_its_number() {
        let sent = body_of(|w| {
            w.int(4).str("hola").int(12);
        });
        let changed = Event::SendPrivateMessage(PrivateMessage::new(4, 1, "Ana".into(), "adios".into()));
        let expected = body_of(|w| {
            w.int(4).str("adios").int(12);
        });
        assert_eq!(write_sent(&sent, &changed), Some(expected));
    }
}
