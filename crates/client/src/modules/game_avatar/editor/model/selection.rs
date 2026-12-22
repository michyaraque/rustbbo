use avatar::kind::PartKind;

use super::super::category::ItemKind;
use super::super::parts::{PartsTab, Tab};
use super::{Editor, GridContent, Request, Session, Side};

impl Editor {
    pub fn select_effect(&mut self, index: usize) {
        let gender = self.gender as usize;
        if self.effects.choose(Some(index), &mut self.figures[gender].effect) {
            self.preview_changed = true;
        }
        self.changed = true;
    }

    pub fn set_figure_effect(&mut self, kind: i32) {
        self.figure_mut().effect = kind;
        self.preview_changed = true;
    }

    pub fn toggle_wardrobe(&mut self, session: &Session) {
        if self.side == Side::Wardrobe {
            self.show_wardrobe_on_update = false;
            self.set_side(session, Side::Nothing);
        } else {
            self.set_side(session, Side::Wardrobe);
        }
    }

    pub(super) fn set_side(&mut self, session: &Session, side: Side) {
        if self.side == side {
            return;
        }
        if side == Side::Wardrobe && !self.wardrobe.initialized() {
            self.requests.push(Request::GetWardrobe);
            self.wardrobe.init(self.config.wardrobe_slots, session.membership);
        }
        self.side = side;
        self.changed = true;
    }

    pub fn set_view_to_category(&mut self, session: &Session, tab: Tab) {
        self.collectible_info = false;
        if tab == Tab::Nfts {
            self.show_wardrobe_on_update = false;
            self.wardrobe_disabled = true;
            self.set_side(session, Side::Nothing);
        } else {
            self.wardrobe_disabled = false;
        }
        match tab.parts() {
            Some(parts) => {
                let index = parts as usize;
                let shown = self.with_generation(session, |models, generation, _| models[index].ensure(generation));
                if let Some(count) = shown {
                    self.grid.show_palettes(count);
                }
                self.grid.visible = false;
                let mut images = std::mem::take(&mut self.images);
                let current = self.parts[index].show(&mut images);
                self.images = images;
                if let Some(kind) = current {
                    self.update_grid(parts, kind);
                }
            }
            None => {
                self.grid.visible = false;
                match tab {
                    Tab::HotLooks if !self.hot_looks_viewed => {
                        self.hot_looks_viewed = true;
                        self.hot_looks.show(self.gender);
                    }
                    Tab::Effects => self.show_effects(),
                    _ => {}
                }
            }
        }
        self.current = Some(tab);
        self.changed = true;
    }

    fn show_effects(&mut self) {
        self.grid.visible = true;
        self.grid.content = Some(GridContent::Effects);
        self.grid.empty = self.effects.show();
        self.grid.palettes = [false, false];
    }

    fn update_grid(&mut self, tab: PartsTab, kind: PartKind) {
        let Some(data) = self.parts[tab as usize].category(kind) else { return };
        self.grid.visible = true;
        self.grid.content = Some(GridContent::Parts(tab, kind));
        if data.parts.is_empty() {
            self.grid.empty = true;
            self.grid.show_palettes(0);
            return;
        }
        self.grid.empty = false;
        if let Some(part) = data.parts.iter().find(|p| p.selected) {
            let layers = part.color_layers as usize;
            self.grid.show_palettes(layers);
        }
    }

    pub fn select_tab(&mut self, session: &Session, tab: Tab) {
        if self.current == Some(tab) {
            return;
        }
        let (mut fallback, mut rollback, mut nft) = (false, false, false);
        if tab != Tab::Effects && tab != Tab::HotLooks {
            if self.has_nft_outfit() && tab == Tab::Nfts {
                nft = true;
            } else if self.has_nft_outfit() {
                fallback = true;
            } else if self.set_nft.is_some() && tab != Tab::Nfts {
                rollback = true;
            }
        }
        if self.has_nft_outfit() && tab == Tab::Effects {
            nft = true;
        }
        self.set_view_to_category(session, tab);
        if fallback {
            self.load_fallback(session);
        } else if rollback {
            self.load_rollback(session);
        } else if nft {
            self.load_nft_figure(session);
        }
    }

    pub fn select_sub_tab(&mut self, tab: PartsTab, name: &str) {
        let Some(kind) = tab.kind_of(name) else { return };
        let mut images = std::mem::take(&mut self.images);
        self.parts[tab as usize].switch(kind, &mut images);
        self.images = images;
        self.update_grid(tab, kind);
        self.changed = true;
    }

    pub fn select_part(&mut self, index: usize) -> bool {
        let Some(GridContent::Parts(tab, kind)) = self.grid.content else { return false };
        let club_ad = {
            let model = &mut self.parts[tab as usize];
            let Some(data) = model.category_mut(kind) else { return false };
            if data.parts.get(index).is_some_and(|p| p.kind == ItemKind::GetMore) {
                if let Some(page) = self.config.clothes_page.clone() {
                    self.requests.push(Request::CatalogPage(page));
                }
                return false;
            }
            let previous = data.selected_part_index();
            data.select_part_index(index as i32);
            match data.current_part() {
                Some(part) if part.disabled => {
                    data.select_part_index(previous);
                    true
                }
                Some(part) => {
                    let (layers, id) = (part.color_layers as usize, part.id());
                    let colors = data.selected_color_ids().unwrap_or_default();
                    self.figures[self.gender as usize].save_part(kind, id, colors);
                    self.preview_changed = true;
                    self.grid.show_palettes(layers);
                    false
                }
                None => false,
            }
        };
        if club_ad {
            self.requests.push(Request::ClubCenter);
        }
        self.changed = true;
        true
    }

    pub fn select_color(&mut self, layer: usize, index: usize) {
        let Some(GridContent::Parts(tab, kind)) = self.grid.content else { return };
        let gender = self.gender as usize;
        let Some(data) = self.parts[tab as usize].category_mut(kind) else { return };
        let previous = data.current_color_index(layer);
        data.select_color_index(index, layer);
        let Some(color) = data.selected_color(layer) else { return };
        if color.disabled {
            if tab != PartsTab::Generic {
                data.select_color_index(previous, layer);
            }
            self.requests.push(Request::ClubCenter);
            self.changed = true;
            return;
        }
        let colors = data.selected_color_ids().unwrap_or_default();
        self.figures[gender].save_colors(kind, colors);
        if tab == PartsTab::Generic {
            let figure = &self.figures[gender];
            let (part, colors) = (figure.part_set_id(kind), figure.stored_colors(kind).map(<[i32]>::to_vec).unwrap_or_default());
            data.select_part_id(part);
            data.select_color_ids(&colors);
        }
        self.preview_changed = true;
        self.changed = true;
    }

    pub fn rotate(&mut self) {
        self.direction = (self.direction + 1) % 8;
        let direction = self.direction;
        self.figure_mut().direction = direction;
    }
}
