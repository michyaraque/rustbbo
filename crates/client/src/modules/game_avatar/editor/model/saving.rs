use avatar::kind::PartKind;

use super::super::category::CategoryData;
use super::super::figure::EditorFigure;
use super::{Editor, Request, Session};

pub const SAVE_TIMEOUT: f32 = 1.5;

impl Editor {
    pub(super) fn save_current_part(figure: &mut EditorFigure, kind: PartKind, data: &CategoryData) {
        if let Some(part) = data.current_part() {
            figure.save_part(kind, part.id(), data.selected_color_ids().unwrap_or_default());
        }
    }

    pub fn save(&mut self, session: &Session) -> bool {
        self.save_timer = Some(SAVE_TIMEOUT);
        self.save_enabled = false;
        self.changed = true;
        if self.has_invalid_sellable(session.owned_sets) {
            if let Some(page) = self.config.clothes_page.clone() {
                self.requests.push(Request::CatalogPage(page));
            }
            return false;
        }
        if self.has_invalid_club_items() {
            self.requests.push(Request::ClubCenter);
            return false;
        }
        self.save_current_selection();
        self.close();
        true
    }

    fn save_current_selection(&mut self) {
        let figure = self.figure().figure_string();
        let gender = self.figure().gender;
        match self.set_nft.take() {
            Some(nft) => {
                self.requests.push(Request::SaveNft(nft.id));
                self.requests.push(Request::GetSelectedNft);
            }
            None => self.requests.push(Request::UpdateFigure { figure, gender }),
        }
        if self.has_nft_outfit() {
            self.nfts.current_token = None;
        }
        if self.effects.take_change() {
            self.requests.push(Request::SelectEffect(self.figure().effect));
        }
    }

    pub fn cancel(&mut self, session: &Session) {
        if self.has_invalid_club_items() {
            self.strip_club_items();
            self.update(session);
        }
        self.close();
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some(left) = self.save_timer.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.save_timer = None;
                self.save_enabled = true;
                self.changed = true;
            }
        }
    }
}
