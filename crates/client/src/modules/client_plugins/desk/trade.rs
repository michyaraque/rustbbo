use plugins::api::TradeHost;
use plugins::belongings::TradeState;
use proto::messages::{AcceptTrading, AddItemsToTrade, CloseTrading, ConfirmAcceptTrading, RemoveItemFromTrade, UnacceptTrading};

use super::Desk;

impl TradeHost for Desk<'_, '_> {
    fn state(&mut self) -> Option<TradeState> {
        self.kept.records.borrow().trade.as_ref()?.state().cloned()
    }

    fn add(&mut self, furni: &[i32]) {
        if !furni.is_empty() {
            self.ctx.post(&AddItemsToTrade(furni.to_vec()));
        }
    }

    fn remove(&mut self, furni: i32) {
        self.ctx.post(&RemoveItemFromTrade(furni));
    }

    fn accept(&mut self) {
        self.ctx.post(&AcceptTrading);
    }

    fn unaccept(&mut self) {
        self.ctx.post(&UnacceptTrading);
    }

    fn confirm(&mut self) {
        self.ctx.post(&ConfirmAcceptTrading);
    }

    fn close(&mut self) {
        self.ctx.post(&CloseTrading);
    }
}
