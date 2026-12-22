use proto::messages::{LtdRaffleResult, RaffleOutcome};
use proto::wire::Reader;

use super::Catalog;
use super::confirm::Confirmation;
use crate::host::{Ctx, Event};
use crate::session::notification::{Notification, NotificationStyle};

pub const ENTERED: &str = "LtdRaffleEntered";
pub const RESULT: &str = "LtdRaffleResult";
pub const CONTAINER: &str = "raffle_container";
const TEXT: &str = "raffle_text";
const RAFFLING: &str = "catalog.purchase.confirmation.dialog.raffling";
const ONGOING: &str = "${notification.raffle.ongoing}";
const DOT_SECONDS: f64 = 0.15;
const MOST_DOTS: usize = 14;

#[derive(Debug, Clone, PartialEq)]
pub struct Raffle {
    started: f64,
    label: String,
    dots: usize,
}

impl Raffle {
    fn new(started: f64, label: String) -> Self {
        Self { started, label, dots: 0 }
    }

    fn advance(&mut self, now: f64) -> Option<String> {
        let dots = ((now - self.started).max(0.0) / DOT_SECONDS) as usize % MOST_DOTS + 1;
        (std::mem::replace(&mut self.dots, dots) != dots).then(|| format!("{}{}", self.label, ".".repeat(dots)))
    }
}

fn result_key(outcome: RaffleOutcome) -> &'static str {
    match outcome {
        RaffleOutcome::Won => "notification.raffle.won",
        RaffleOutcome::Lost => "notification.raffle.lost",
    }
}

fn notify(ctx: &mut Ctx, text: impl Into<String>) {
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Limited)));
}

impl Confirmation {
    pub fn animate_raffle(&mut self, now: f64) {
        let Some(text) = self.raffle.as_mut().and_then(|raffle| raffle.advance(now)) else { return };
        self.window.caption(TEXT, text);
    }

    fn enter_raffle(&mut self, raffle: Raffle) {
        self.raffle = Some(raffle);
        self.window.show(CONTAINER, true);
        self.window.arrange();
    }
}

impl Catalog {
    pub(super) fn enter_raffle(&mut self, ctx: &Ctx) {
        let label = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(RAFFLING)).unwrap_or_default();
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.enter_raffle(Raffle::new(ctx.time(), label));
        }
    }

    pub(super) fn raffle_drawn(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(result) = LtdRaffleResult::parse(r) else { return };
        self.confirmation = None;
        let key = result_key(result.outcome);
        let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| key.to_owned());
        notify(ctx, text);
    }

    pub(super) fn close_confirmation(&mut self, ctx: &mut Ctx) {
        if self.confirmation.take().is_some_and(|confirmation| confirmation.raffle.is_some()) {
            notify(ctx, ONGOING);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dots_grow_and_start_again() {
        let mut raffle = Raffle::new(10.0, "Wait".into());
        assert_eq!(raffle.advance(10.0).as_deref(), Some("Wait."));
        assert_eq!(raffle.advance(10.1), None);
        assert_eq!(raffle.advance(10.31).as_deref(), Some("Wait..."));
        assert_eq!(raffle.advance(10.0 + 13.5 * DOT_SECONDS).map(|text| text.len()), Some(4 + MOST_DOTS));
        assert_eq!(raffle.advance(10.0 + 14.5 * DOT_SECONDS).as_deref(), Some("Wait."));
    }
}
