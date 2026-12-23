use crate::belongings::TradeState;

/// The trade with another user. `user.trade()` asks somebody for one.
#[plugin_macros::calls(Trade)]
pub trait TradeHost {
    /// The open trade, with what each one offers.
    #[needs(SeeTrade)]
    fn state(&mut self) -> Option<TradeState>;

    /// Adds furni of your inventory, by their number. `furni.offer()` does the same.
    #[needs(Trade)]
    fn add(&mut self, furni: &[i32]);

    /// Takes back one of the furni you offer, by its number.
    #[needs(Trade)]
    fn remove(&mut self, furni: i32);

    /// Accepts what is offered now. If something changes later it has to be accepted again.
    #[needs(Trade)]
    fn accept(&mut self);

    /// Takes back your acceptance.
    #[needs(Trade)]
    fn unaccept(&mut self);

    /// Confirms it for good, once both have accepted. It cannot be undone.
    #[needs(Trade)]
    fn confirm(&mut self);

    /// Closes it without exchanging anything.
    #[needs(Trade)]
    fn close(&mut self);
}
