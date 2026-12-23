use plugins::api::ShopHost;
use plugins::events::EventKind;

use super::Desk;
use super::things::kind_named;
use crate::host::Event;
use crate::modules::client_plugins::records::shop::NORMAL;
use crate::modules::client_plugins::translate::answers::MINE;

const NO_OFFER: i32 = -1;

impl ShopHost for Desk<'_, '_> {
    fn ask_pages(&mut self) {
        self.await_answer(EventKind::ShopPages, MINE);
        self.ctx.send("GetCatalogIndex", |w| {
            w.str(NORMAL);
        });
    }

    fn ask_offers(&mut self, page: i32) {
        self.await_answer(EventKind::ShopOffers, page);
        self.ctx.send("GetCatalogPage", |w| {
            w.int(page).int(NO_OFFER).str(NORMAL);
        });
    }

    fn open(&mut self, page: i32) {
        self.open_offer(page, NO_OFFER);
    }

    fn open_offer(&mut self, page: i32, offer: i32) {
        self.ctx.emit(Event::OpenCatalogPageById { page_id: page, offer_id: offer });
    }

    fn ask_to_buy(&mut self, page: i32, offer: i32) {
        self.ctx.emit(Event::ConfirmPurchase { page_id: page, offer_id: offer });
    }

    fn open_furni(&mut self, furni: &str) -> bool {
        let Some(boot) = self.ctx.state.boot.as_ref() else { return false };
        let sold = kind_named(&boot.gamedata, furni, |kind| kind.offer_id > 0);
        let offer_id = sold.map(|(kind, _)| kind.offer_id);
        if let Some(offer_id) = offer_id {
            self.ctx.emit(Event::OpenCatalogOffer { offer_id });
        }
        offer_id.is_some()
    }
}
