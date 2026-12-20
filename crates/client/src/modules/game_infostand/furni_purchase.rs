use crate::session::builders_club::{BuilderInsert, InsertSource};
use crate::host::{Ctx, Event, Placement};

const PLACEMENT_PAGE_ID: i32 = -1;
pub(super) const MAX_CLUB_FURNI_ID: i32 = i32::MAX;
pub(super) const MIN_CLUB_FURNI_ID: i32 = MAX_CLUB_FURNI_ID - 65535;
pub(super) const MAX_TEMP_FURNI_ID: i32 = MIN_CLUB_FURNI_ID - 1;
pub(super) const MIN_TEMP_FURNI_ID: i32 = MAX_TEMP_FURNI_ID - 16383;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Offers {
    pub(super) purchase: i32,
    pub(super) rent: i32,
    pub(super) builders_club: i32,
    pub(super) buyout: bool,
    pub(super) rent_buyout: bool,
    pub(super) available_for_builders_club: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PurchaseButtons {
    pub(super) place_more: bool,
    pub(super) catalog: bool,
    pub(super) rent: bool,
    pub(super) extend: bool,
    pub(super) buyout: bool,
}

impl PurchaseButtons {
    pub(super) fn of(is_owner: bool, rented: bool, offers: Offers, can_place_with_bc: bool, place_more_enabled: bool) -> Self {
        let renting = is_owner && rented;
        Self {
            place_more: offers.builders_club >= 0 && offers.available_for_builders_club && can_place_with_bc && place_more_enabled,
            catalog: !renting && offers.purchase >= 0,
            rent: !renting && offers.rent >= 0,
            extend: renting && offers.rent_buyout,
            buyout: renting && offers.buyout,
        }
    }

    pub(super) fn visible(self) -> [bool; 5] {
        [self.place_more, self.catalog, self.rent, self.extend, self.buyout]
    }

    pub(super) fn any(self) -> bool {
        self.visible().contains(&true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    None,
    BuildersClub,
    Temporary,
    User(i32),
}

impl Owner {
    pub(super) fn of(furni_id: i32, owner_id: i32) -> Self {
        match furni_id {
            MIN_CLUB_FURNI_ID..=MAX_CLUB_FURNI_ID => Self::BuildersClub,
            MIN_TEMP_FURNI_ID..=MAX_TEMP_FURNI_ID => Self::Temporary,
            _ if owner_id == 0 => Self::None,
            _ => Self::User(owner_id),
        }
    }
}

pub(super) fn place_more(ctx: &mut Ctx, offers: Option<(Offers, Owner)>, kind: Option<(i32, bool)>) {
    let (Some((offers, _)), Some((type_id, wall))) = (offers, kind) else { return };
    if ctx.state.room.is_none() {
        return;
    }
    let offer_id = offers.builders_club;
    let insert = BuilderInsert { source: InsertSource::Infostand, page_id: PLACEMENT_PAGE_ID, offer_id, extra: String::new(), keep: true };
    ctx.state.builders_club.insert = Some(insert);
    ctx.state.placing = Some(Placement::Builder { offer_id, type_id, wall });
}

pub(super) fn open_owner(ctx: &mut Ctx, offers: Option<(Offers, Owner)>) {
    match offers {
        Some((_, Owner::User(user_id))) => ctx.post(&proto::messages::GetExtendedProfile { user_id, open: true }),
        Some((offers, Owner::BuildersClub)) if offers.available_for_builders_club && offers.purchase >= 0 => {
            ctx.emit(Event::OpenBuilderCatalogOffer { offer_id: offers.purchase })
        }
        Some((_, Owner::BuildersClub)) => ctx.emit(Event::ToggleBuilderCatalog),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERS: Offers =
        Offers { purchase: 10, rent: 11, builders_club: 12, buyout: true, rent_buyout: true, available_for_builders_club: true };

    #[test]
    fn purchase_buttons_follow_the_rent_state() {
        let bought = PurchaseButtons::of(false, false, OFFERS, false, true);
        assert_eq!(bought, PurchaseButtons { place_more: false, catalog: true, rent: true, extend: false, buyout: false });
        let renting = PurchaseButtons::of(true, true, OFFERS, false, true);
        assert_eq!(renting, PurchaseButtons { place_more: false, catalog: false, rent: false, extend: true, buyout: true });
        let none =
            Offers { purchase: -1, rent: -1, builders_club: -1, buyout: false, rent_buyout: false, available_for_builders_club: false };
        assert!(!PurchaseButtons::of(false, false, none, true, true).any());
        assert!(PurchaseButtons::of(false, false, OFFERS, true, true).place_more);
        assert!(!PurchaseButtons::of(false, false, OFFERS, true, false).place_more);
    }

    #[test]
    fn builders_club_and_temporary_ids_have_their_own_owner() {
        assert_eq!(Owner::of(MAX_CLUB_FURNI_ID, 7), Owner::BuildersClub);
        assert_eq!(Owner::of(MIN_TEMP_FURNI_ID, 7), Owner::Temporary);
        assert_eq!(Owner::of(40, 0), Owner::None);
        assert_eq!(Owner::of(40, 7), Owner::User(7));
    }
}
