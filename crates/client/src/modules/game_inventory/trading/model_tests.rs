use proto::messages::{StuffData, TradeItem, TradeOffer, TradeOpenFailed, TradingClose, TradingItemList};

use super::super::offer::populate;
use super::*;

const ME: i32 = 7;
const PEER: i32 = 9;

fn started() -> TradingModel {
    let mut model = TradingModel::default();
    model.start((ME, "Mia".into(), true), (PEER, "Teo".into(), true)).unwrap();
    model.drain();
    model
}

fn item(id: i32, type_id: i32) -> TradeItem {
    TradeItem {
        id,
        wall: false,
        ref_id: id + 500,
        type_id,
        category: 1,
        groupable: true,
        data: StuffData::default(),
        created: (2, 3, 2021),
        extra: 0,
    }
}

fn offers(model: &mut TradingModel, own: Vec<TradeItem>, other: Vec<TradeItem>) {
    let list = TradingItemList {
        first: TradeOffer { user_id: PEER, num_items: other.len() as i32, items: other, num_credits: 0 },
        second: TradeOffer { user_id: ME, num_items: own.len() as i32, items: own, num_credits: 0 },
    };
    model.update_items(list, |items| populate(items, |_| false));
}

fn kind(data: &StuffData) -> OfferedKind<'_> {
    OfferedKind { wall: false, type_id: 30, category: 1, groupable: true, data }
}

#[test]
fn full_trade_runs_through_countdown_to_completion() {
    let mut model = started();
    assert_eq!(model.state(), TradeState::Running);
    offers(&mut model, vec![item(1, 30)], vec![item(2, 31)]);
    model.press_accept().unwrap();
    assert_eq!(model.drain(), [Output::Send(Request::Accept)]);
    model.accept(ME, true);
    model.accept(PEER, true);
    model.confirmation().unwrap();
    assert_eq!((model.state(), model.counter()), (TradeState::Countdown, 3));
    assert!(model.tick(1.0).unwrap());
    assert_eq!(model.counter(), 2);
    model.tick(2.0).unwrap();
    assert_eq!(model.state(), TradeState::Confirming);
    model.press_accept().unwrap();
    assert_eq!(model.state(), TradeState::Confirmed);
    assert_eq!(model.drain(), [Output::Send(Request::ConfirmAccept)]);
    model.completed().unwrap();
    assert_eq!(model.state(), TradeState::Ready);
    assert_eq!(model.drain(), [Output::SubViewClosed]);
}

#[test]
fn accepting_with_an_empty_counter_offer_warns_about_scams() {
    let mut model = started();
    offers(&mut model, vec![item(1, 30)], vec![]);
    model.press_accept().unwrap();
    assert_eq!(model.drain(), [Output::Alert(TradeAlert::Scam), Output::Send(Request::Accept)]);
    model.accept(ME, true);
    model.press_accept().unwrap();
    assert_eq!(model.drain(), [Output::Send(Request::Unaccept)]);
}

#[test]
fn new_offers_reset_both_accepts() {
    let mut model = started();
    model.accept(ME, true);
    model.accept(PEER, true);
    offers(&mut model, vec![item(1, 30)], vec![]);
    assert!(!model.own.accepts && !model.other.accepts);
}

#[test]
fn closing_a_running_trade_sends_close_and_hides_the_sub_view() {
    let mut model = started();
    model.close().unwrap();
    assert_eq!(model.state(), TradeState::Ready);
    assert_eq!(model.drain(), [Output::Send(Request::Close), Output::SubViewClosed]);
}

#[test]
fn closed_by_the_other_user_alerts_and_closes() {
    let mut model = started();
    model.closed(TradingClose { user_id: PEER, reason: 0 }, false).unwrap();
    let out = model.drain();
    assert_eq!(out[0], Output::Alert(TradeAlert::OtherCancelled));
    assert!(!model.running());
    model.closed(TradingClose { user_id: PEER, reason: 0 }, false).unwrap();
    assert!(model.drain().is_empty());
}

#[test]
fn commit_errors_alert_only_when_enabled() {
    let mut model = started();
    model.closed(TradingClose { user_id: ME, reason: TradingClose::COMMIT_ERROR }, false).unwrap();
    assert!(!model.drain().iter().any(|o| matches!(o, Output::Alert(_))));
    let mut model = started();
    model.closed(TradingClose { user_id: ME, reason: TradingClose::COMMIT_ERROR }, true).unwrap();
    assert_eq!(model.drain()[0], Output::Alert(TradeAlert::CommitError));
}

#[test]
fn modifying_during_countdown_returns_to_running_and_stops_the_timer() {
    let mut model = started();
    model.confirmation().unwrap();
    model.set_state(TradeState::Running).unwrap();
    model.tick(5.0).unwrap();
    assert_eq!(model.state(), TradeState::Running);
}

#[test]
fn invalid_transitions_are_rejected() {
    let mut model = started();
    assert_eq!(model.set_state(TradeState::Confirmed), Err(InvalidTransition { from: TradeState::Running, to: TradeState::Confirmed }));
    assert_eq!(model.completed(), Err(InvalidTransition { from: TradeState::Running, to: TradeState::Completed }));
}

#[test]
fn declining_while_confirming_sends_confirm_decline() {
    let mut model = started();
    model.confirmation().unwrap();
    model.tick(3.0).unwrap();
    model.press_cancel();
    assert_eq!(model.drain(), [Output::Send(Request::ConfirmDecline)]);
}

#[test]
fn nine_groups_fill_the_trade_unless_the_item_stacks() {
    let mut model = started();
    let own = (0..9).map(|i| item(i, 30 + i)).collect();
    offers(&mut model, own, vec![]);
    let data = StuffData::default();
    assert!(model.can_add_item(&kind(&data)));
    let other = OfferedKind { type_id: 99, ..kind(&data) };
    assert!(!model.can_add_item(&other));
    model.add_items(&[50, 51], &kind(&data));
    assert_eq!(model.drain(), [Output::Send(Request::AddItems(vec![50, 51]))]);
    model.add_items(&[60, 61], &other);
    assert!(model.drain().is_empty());
}

#[test]
fn ungroupable_items_are_offered_one_at_a_time() {
    let mut model = started();
    let data = StuffData::default();
    model.add_items(&[3, 4], &OfferedKind { groupable: false, ..kind(&data) });
    assert_eq!(model.drain(), [Output::Send(Request::AddItem(4))]);
}

#[test]
fn removing_uses_the_top_item_of_the_group_and_is_locked_by_accepting() {
    let mut model = started();
    offers(&mut model, vec![item(1, 30), item(2, 30)], vec![]);
    model.remove_item(0);
    assert_eq!(model.drain(), [Output::Send(Request::RemoveItem(2))]);
    model.accept(ME, true);
    model.remove_item(0);
    assert!(model.drain().is_empty());
    assert_eq!(model.own_item_refs().collect::<Vec<_>>(), [501, 502]);
}

#[test]
fn disabled_accounts_and_open_failures_notify() {
    let mut model = TradingModel::default();
    model.start((ME, "Mia".into(), false), (PEER, "Teo".into(), true)).unwrap();
    assert_eq!(model.drain(), [Output::OwnNotification(OWN_DISABLED)]);
    model.open_failed(TradeOpenFailed { reason: TradeOpenFailed::OTHER_USER_ALREADY_TRADING, other_user_name: "Teo".into() });
    model.open_failed(TradeOpenFailed { reason: 3, other_user_name: "Teo".into() });
    assert_eq!(
        model.drain(),
        [Output::Alert(TradeAlert::AlreadyOpen), Output::Alert(TradeAlert::OpenFailed { reason: 3, other_user_name: "Teo".into() })]
    );
}
