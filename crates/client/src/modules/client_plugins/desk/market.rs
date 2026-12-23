use plugins::api::MarketHost;
use plugins::events::EventKind;
use plugins::market::{MarketSearch, SaleState};
use proto::messages::{GetMarketplaceItemStats, GetMarketplaceOwnOffers};

use super::Desk;
use super::things::kind_named;
use crate::modules::client_plugins::records::about;
use crate::modules::client_plugins::records::market::{category, request};

impl MarketHost for Desk<'_, '_> {
    fn ask(&mut self, search: &MarketSearch) {
        self.await_answer(EventKind::MarketFound, about(search));
        self.ctx.post(&request(search));
    }

    fn ask_prices(&mut self, furni: &str) {
        let Some(boot) = self.ctx.state.boot.as_ref() else { return };
        let found = kind_named(&boot.gamedata, furni, |_| true);
        let Some((type_id, is_wall)) = found.map(|(kind, is_wall)| (kind.id, is_wall)) else { return };
        let category = if is_wall { GetMarketplaceItemStats::WALL } else { GetMarketplaceItemStats::FLOOR };
        self.await_answer(EventKind::MarketPrices, about(&(category, type_id)));
        self.ctx.post(&GetMarketplaceItemStats { category, type_id, extra: None });
    }

    fn ask_sales(&mut self, state: SaleState) {
        self.await_answer(EventKind::MarketSales, category(state));
        self.ctx.post(&GetMarketplaceOwnOffers(category(state)));
    }
}
