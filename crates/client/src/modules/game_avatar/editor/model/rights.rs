use super::super::category::Rules;
use super::super::parts::PartsModel;
use super::{CLUB, Editor, Request, Session, Side, VIP};

impl Editor {
    pub fn club_level(&self) -> i32 {
        if self.club_member_level != 0 { self.club_member_level } else { self.session_club }
    }

    pub fn has_nft_outfit(&self) -> bool {
        self.nfts.current_token.is_some()
    }

    pub(super) fn rules<'a>(&self, session: &Session<'a>) -> Rules<'a> {
        Rules {
            gender: self.gender,
            club_level: self.club_level(),
            dimmed: self.config.dimmed,
            club_items_first: self.config.club_items_first,
            sellable_support: self.config.sellable_support,
            owned_sets: session.owned_sets,
            development: false,
        }
    }

    pub fn set_rights(&mut self, session: &Session, club: i32) {
        self.club_member_level = if club != 0 { VIP } else { 0 };
        self.update(session);
    }

    pub(super) fn view_update(&mut self, session: &Session) {
        let mut side = if self.side == Side::Wardrobe || self.show_wardrobe_on_update { Side::Wardrobe } else { Side::Nothing };
        if !self.side_enabled {
            side = Side::Nothing;
        }
        if self.has_invalid_club_items() {
            self.strip_club_items();
            self.update(session);
        }
        if self.has_invalid_sellable(session.owned_sets) {
            self.strip_invalid_sellable(session.owned_sets);
        }
        self.set_side(session, side);
        if let Some(tab) = self.current {
            self.set_view_to_category(session, tab);
        }
        self.changed = true;
    }

    pub fn has_invalid_club_items(&self) -> bool {
        let level = self.club_level();
        self.parts.iter().flat_map(PartsModel::categories).any(|c| c.has_club_selections_over(level))
    }

    pub fn has_invalid_sellable(&self, owned: &[i32]) -> bool {
        self.parts.iter().flat_map(PartsModel::categories).any(|c| c.has_invalid_sellable(owned))
    }

    pub(super) fn strip_club_items(&mut self) {
        let level = self.club_level();
        let figure = &mut self.figures[self.gender as usize];
        for model in &mut self.parts {
            for (kind, data) in model.categories_mut() {
                let items = data.strip_club_items_over(level);
                let colors = data.strip_club_colors_over(level);
                if items || colors {
                    Self::save_current_part(figure, kind, data);
                }
            }
        }
        self.preview_changed = true;
        self.changed = true;
    }

    fn strip_invalid_sellable(&mut self, owned: &[i32]) {
        let figure = &mut self.figures[self.gender as usize];
        for model in &mut self.parts {
            for (kind, data) in model.categories_mut() {
                if data.strip_invalid_sellable(owned) {
                    Self::save_current_part(figure, kind, data);
                }
            }
        }
        self.preview_changed = true;
        self.changed = true;
    }

    pub(super) fn verify_club(&mut self) -> bool {
        if self.session_club >= CLUB {
            return true;
        }
        self.requests.push(Request::ClubCenter);
        false
    }
}
