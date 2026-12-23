use plugins::events::{Event, EventKind, TradeAsked, TradeOpened};
use proto::messages::TradingOpen;
use proto::wire::Reader;

use super::Translation;
use crate::host::State;
use crate::modules::client_plugins::people::user_of;
use crate::modules::client_plugins::records::trade::name_of;

pub const RECEIVED: &[Translation] = &[Translation::told("TradingOpen", EventKind::TradeOpened, read_opened)];
pub const SENT: &[Translation] = &[Translation::told("OpenTrading", EventKind::TradeAsked, read_asked)];

fn read_opened(state: &State, body: &[u8]) -> Option<Event> {
    let open = TradingOpen::parse(&mut Reader::new(body)).ok()?;
    let was_asked_by_them = state.me.as_ref()?.id != open.user_id;
    let their_id = if was_asked_by_them { open.user_id } else { open.other_user_id };
    Some(TradeOpened::new(name_of(state, their_id).unwrap_or_default(), was_asked_by_them).into())
}

fn read_asked(state: &State, body: &[u8]) -> Option<Event> {
    let user = user_of(state, Reader::new(body).int().ok()?)?;
    Some(TradeAsked::new(user.name).into())
}
