use plugins::belongings::{TradeSide, TradeState, TradedFurni};
use plugins::events::{Event, TradeChanged, TradeClosed, TradeCompleted};
use proto::messages::{TradeOffer, TradingAccept, TradingItemList, TradingOpen, UnitKind};
use proto::wire::{Reader, WireResult};

use crate::host::State;
use crate::modules::client_plugins::desk::things::{class_with_type, poster_code};

struct Open {
    my_id: i32,
    state: TradeState,
}

/// The trade that is open, as the hotel says it.
#[derive(Default)]
pub struct Trade {
    open: Option<Open>,
}

/// The name of somebody of the room, by the number of their account.
pub fn name_of(state: &State, id: i32) -> Option<String> {
    let mut units = state.units.map.values();
    units.find(|unit| unit.info.kind == UnitKind::User && unit.info.web_id == id).map(|unit| unit.info.name.clone())
}

fn offered(state: &State, side: &mut TradeSide, offer: &TradeOffer) {
    let furni = offer.items.iter().map(|item| {
        let poster = item.data.state.parse().map(poster_code).unwrap_or_default();
        TradedFurni { id: item.id, class: class_with_type(state, item.type_id, item.wall, &poster) }
    });
    side.furni = furni.collect();
    side.credits = offer.num_credits;
    side.has_accepted = false;
}

impl Trade {
    pub fn state(&self) -> Option<&TradeState> {
        self.open.as_ref().map(|open| &open.state)
    }

    pub fn hear(&mut self, state: &State, name: &str, r: &mut Reader, happened: &mut Vec<Event>) -> WireResult<()> {
        if name == "TradingOpen" {
            let Some(my_id) = state.me.as_ref().map(|me| me.id) else { return Ok(()) };
            let open = TradingOpen::parse(r)?;
            let their_id = if open.user_id == my_id { open.other_user_id } else { open.user_id };
            let side = |id| TradeSide { name: name_of(state, id).unwrap_or_default(), ..TradeSide::default() };
            self.open = Some(Open { my_id, state: TradeState { mine: side(my_id), theirs: side(their_id), is_confirming: false } });
            return Ok(());
        }
        let Some(open) = self.open.as_mut() else { return Ok(()) };
        match name {
            "TradingItemList" => {
                let list = TradingItemList::parse(r)?;
                let (mine, theirs) = if list.first.user_id == open.my_id { (list.first, list.second) } else { (list.second, list.first) };
                offered(state, &mut open.state.mine, &mine);
                offered(state, &mut open.state.theirs, &theirs);
                open.state.is_confirming = false;
            }
            "TradingAccept" => {
                let accept = TradingAccept::parse(r)?;
                let side = if accept.user_id == open.my_id { &mut open.state.mine } else { &mut open.state.theirs };
                side.has_accepted = accept.accepts;
            }
            "TradingConfirmation" => open.state.is_confirming = true,
            "TradingCompleted" => {
                happened.extend(self.open.take().map(|open| TradeCompleted { trade: open.state }.into()));
                return Ok(());
            }
            "TradingClose" => {
                happened.extend(self.open.take().map(|open| TradeClosed { name: open.state.theirs.name }.into()));
                return Ok(());
            }
            _ => return Ok(()),
        }
        happened.push(TradeChanged { trade: open.state.clone() }.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::{Me, Settings};
    use crate::modules::client_plugins::translate::body_of;

    fn hear(trade: &mut Trade, name: &str, body: &[u8]) -> Vec<Event> {
        let mut happened = Vec::new();
        let mut state = Engine::new(Settings::default(), |_| {}).state;
        state.me = Some(Me { id: 7, ..Me::default() });
        trade.hear(&state, name, &mut Reader::new(body), &mut happened).expect("a message");
        happened
    }

    #[test]
    fn a_trade_is_followed_until_it_ends() {
        let mut trade = Trade::default();
        let open = TradingOpen { user_id: 3, user_can_trade: true, other_user_id: 7, other_user_can_trade: true };
        assert!(hear(&mut trade, "TradingAccept", &[]).is_empty());
        hear(&mut trade, "TradingOpen", &body_of(|w| open.write(w)));
        let offer = |user_id, num_credits| TradeOffer { user_id, items: Vec::new(), num_items: 0, num_credits };
        let list = TradingItemList { first: offer(3, 50), second: offer(7, 0) };
        let changed = hear(&mut trade, "TradingItemList", &body_of(|w| list.write(w)));
        let Some(Event::TradeChanged(TradeChanged { trade: now })) = changed.first() else { panic!("{changed:?}") };
        assert_eq!((now.mine.credits, now.theirs.credits), (0, 50));
        hear(&mut trade, "TradingAccept", &body_of(|w| TradingAccept { user_id: 7, accepts: true }.write(w)));
        hear(&mut trade, "TradingConfirmation", &[]);
        assert!(trade.state().is_some_and(|now| now.mine.has_accepted && !now.theirs.has_accepted && now.is_confirming));
        assert!(matches!(hear(&mut trade, "TradingCompleted", &[])[..], [Event::TradeCompleted(_)]));
        assert!(trade.state().is_none() && hear(&mut trade, "TradingClose", &[]).is_empty());
    }
}
