use proto::messages::{HotLook, NftWardrobeItem, NftWardrobeSelection, OutfitData};

use super::super::parts::Tab;
use super::super::wardrobe::Membership;
use super::{Editor, Request, Session};

impl Editor {
    pub fn store_outfit(&mut self, slot: i32) {
        if !self.verify_club() {
            return;
        }
        let (figure, gender) = (self.figure().figure_string(), self.gender);
        let Some(entry) = self.wardrobe.slots.iter_mut().find(|s| s.id == slot) else { return };
        entry.store(figure.clone(), gender);
        self.requests.push(Request::SaveWardrobe { slot, figure, gender });
        self.changed = true;
    }

    pub fn wear_outfit(&mut self, session: &Session, slot: i32) {
        if !self.verify_club() {
            return;
        }
        let Some((figure, gender)) = self.wardrobe.slots.iter().find(|s| s.id == slot).and_then(|s| Some((s.figure.clone()?, s.gender())))
        else {
            return;
        };
        self.set_nft_outfit(None);
        let club = self.club_level();
        self.load_avatar(session, &figure, gender.code(), club);
    }

    pub fn receive_wardrobe(&mut self, outfits: &[OutfitData], membership: Membership) {
        if self.wardrobe.update_slots(outfits, membership) {
            self.changed = true;
        }
    }

    pub fn receive_hot_looks(&mut self, looks: &[HotLook]) {
        self.hot_looks.receive(looks);
        if self.hot_looks_viewed {
            self.hot_looks.show(self.gender);
        }
        self.changed = true;
    }

    pub fn select_hot_look(&mut self, session: &Session, index: usize) {
        let Some(look) = self.hot_looks.shown.get(index).cloned() else { return };
        if look.figure.is_empty() {
            return;
        }
        let club = self.club_level();
        self.load_avatar(session, &look.figure, look.gender.code(), club);
    }

    pub fn receive_nfts(&mut self, items: Vec<NftWardrobeItem>) {
        self.nfts.items = items;
        self.nfts.selected = None;
        self.changed = true;
    }

    pub fn receive_nft_selection(&mut self, session: &Session, selection: NftWardrobeSelection) {
        self.nfts.current_token = Some(selection.token_id);
        self.nfts.fallback = Some((selection.fallback_figure, selection.fallback_gender));
        if self.has_nft_outfit() && self.current != Some(Tab::Nfts) {
            self.load_fallback(session);
        }
    }

    pub fn select_nft(&mut self, session: &Session, index: usize) {
        let item = self.nfts.items.get(index).cloned();
        if let Some(item) = &item {
            if item.figure.is_empty() {
                return;
            }
            self.set_nft_outfit(Some(item.clone()));
            let club = self.club_member_level;
            self.load_avatar(session, &item.figure, &item.gender, club);
        }
        self.nfts.selected = item.map(|_| index);
        self.collectible_info = self.nfts.selected.is_some();
        self.changed = true;
    }

    fn set_nft_outfit(&mut self, nft: Option<NftWardrobeItem>) {
        self.set_nft = nft;
        self.saved = (self.figure().figure_string(), self.figure().gender);
    }

    pub(super) fn load_fallback(&mut self, session: &Session) {
        let Some((figure, gender)) = self.nfts.fallback.clone().filter(|(f, _)| !f.is_empty()) else { return };
        let club = self.club_member_level;
        self.load_avatar(session, &figure, &gender, club);
    }

    pub(super) fn load_rollback(&mut self, session: &Session) {
        if self.set_nft.is_some() {
            let (figure, gender) = self.saved.clone();
            let club = self.club_member_level;
            self.load_avatar(session, &figure, gender.code(), club);
        }
    }

    pub(super) fn load_nft_figure(&mut self, session: &Session) {
        let club = self.club_member_level;
        if let Some(nft) = self.set_nft.clone() {
            self.load_avatar(session, &nft.figure, &nft.gender, club);
            return;
        }
        let Some(token) = self.nfts.current_token.clone() else { return };
        if let Some(item) = self.nfts.items.iter().find(|i| i.token_id == token).cloned() {
            self.set_nft_outfit(Some(item.clone()));
            self.load_avatar(session, &item.figure, &item.gender, club);
        }
    }
}
