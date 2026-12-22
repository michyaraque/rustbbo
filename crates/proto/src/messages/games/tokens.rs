use super::parse_list;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameTokenOffer {
    pub offer_id: i32,
    pub localization_id: String,
    pub credits: i32,
    pub activity_points: i32,
    pub activity_point_type: i32,
}

impl GameTokenOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            offer_id: r.int()?,
            localization_id: r.string()?,
            credits: r.int()?,
            activity_points: r.int()?,
            activity_point_type: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.offer_id).str(&self.localization_id).int(self.credits).int(self.activity_points).int(self.activity_point_type);
    }
}

pub fn parse_game_token_offers(r: &mut Reader) -> WireResult<Vec<GameTokenOffer>> {
    parse_list(r, GameTokenOffer::parse)
}

int_message!(GetGameTokenOffers() = "GetSnowWarGameTokensOffer");
int_message!(PurchaseGameTokens(offer_id) = "PurchaseSnowWarGameTokensOffer");
