use framework::Bus;
use proto::messages::games::{GetGameTokenOffers, PurchaseGameTokens};

use super::super::directory::TokenPack;
use super::super::event::SnowWarEvent;
use super::super::{emit, post};
use super::SnowWar;
use crate::host::Client;

const TOKENS_CLICKED_AFTER_GAME: &str = "gameFramework.buyTokens.clicked.rematchView";
const TOKENS_CLICKED: &str = "gameFramework.buyTokens.clicked.frontView";

impl SnowWar {
    pub fn click_token_pack(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        self.buy_tokens(pack, bus);
        self.log(TOKENS_CLICKED, bus);
    }

    pub fn buy_more_games(&self, bus: &mut Bus<Client>) {
        self.buy_tokens(TokenPack::Small, bus);
        self.log(TOKENS_CLICKED_AFTER_GAME, bus);
    }

    pub(super) fn buy_tokens(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        match self.directory.token_offer(pack) {
            Some(offer) => emit(bus, SnowWarEvent::TokenPurchaseRequested(offer.clone())),
            None => post(bus, &GetGameTokenOffers {}),
        }
    }

    pub fn purchase_tokens(&self, pack: TokenPack, bus: &mut Bus<Client>) {
        if let Some(offer) = self.directory.token_offer(pack) {
            post(bus, &PurchaseGameTokens { offer_id: offer.offer_id });
        }
    }
}
