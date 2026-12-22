use avatar::figure::FigureData;
use avatar::kind::PartKind;
use proto::messages::{HotLook, NftWardrobeItem, NftWardrobeSelection, OutfitData};

use super::category::{CategoryData, ItemKind, Rules};
use super::effects::EditorEffects;
use super::figure::{EditorFigure, Gender, PREVIEW_DIRECTION};
use super::parts::{Generation, PartsModel, PartsTab, Tab, TabImage};
use super::wardrobe::{HotLooks, Membership, Nfts, Wardrobe};

pub const SAVE_TIMEOUT: f32 = 1.5;
const VIP: i32 = 2;
const CLUB: i32 = 1;
const NO_CLUB: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    UpdateFigure { figure: String, gender: Gender },
    SaveNft(String),
    GetSelectedNft,
    GetWardrobe,
    SaveWardrobe { slot: i32, figure: String, gender: Gender },
    ClubCenter,
    CatalogPage(String),
    SelectEffect(i32),
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub dimmed: bool,
    pub club_items_first: bool,
    pub sellable_support: bool,
    pub wardrobe_slots: i32,
    pub clothes_page: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Nothing,
    Wardrobe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridContent {
    Parts(PartsTab, PartKind),
    Effects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub visible: bool,
    pub content: Option<GridContent>,
    pub empty: bool,
    pub palettes: [bool; 2],
    pub split: bool,
}

impl Grid {
    fn show_palettes(&mut self, count: usize) {
        match count {
            0 => self.palettes = [false, false],
            1 => {
                self.palettes = [true, false];
                self.split = false;
            }
            _ => {
                self.palettes = [true, true];
                self.split = true;
            }
        }
    }
}

pub struct Session<'a> {
    pub data: &'a FigureData,
    pub club_level: i32,
    pub membership: Membership,
    pub owned_sets: &'a [i32],
}

pub struct Editor {
    figures: [EditorFigure; 2],
    pub gender: Gender,
    figure_string: String,
    club_member_level: i32,
    session_club: i32,
    pub config: Config,
    pub parts: Vec<PartsModel>,
    pub hot_looks: HotLooks,
    pub nfts: Nfts,
    set_nft: Option<NftWardrobeItem>,
    saved: (String, Gender),
    pub wardrobe: Wardrobe,
    pub side: Side,
    show_wardrobe_on_update: bool,
    pub side_enabled: bool,
    pub current: Option<Tab>,
    pub grid: Grid,
    pub images: Vec<TabImage>,
    pub requests: Vec<Request>,
    pub save_enabled: bool,
    save_timer: Option<f32>,
    direction: u8,
    pub wardrobe_disabled: bool,
    pub collectible_info: bool,
    pub open: bool,
    pub changed: bool,
    pub preview_changed: bool,
    hot_looks_viewed: bool,
    pub effects: EditorEffects,
}

impl Editor {
    pub fn new(config: Config) -> Self {
        Self {
            figures: [
                EditorFigure::new(Gender::Male.default_figure(), Gender::Male),
                EditorFigure::new(Gender::Female.default_figure(), Gender::Female),
            ],
            gender: Gender::Male,
            figure_string: String::new(),
            club_member_level: 0,
            session_club: 0,
            config,
            parts: PartsTab::ALL.into_iter().map(PartsModel::new).collect(),
            hot_looks: HotLooks::default(),
            nfts: Nfts::default(),
            set_nft: None,
            saved: (Gender::Male.default_figure().to_string(), Gender::Male),
            wardrobe: Wardrobe::default(),
            side: Side::Nothing,
            show_wardrobe_on_update: true,
            side_enabled: false,
            current: None,
            grid: Grid { visible: true, content: None, empty: false, palettes: [true, true], split: true },
            images: Vec::new(),
            requests: Vec::new(),
            save_enabled: true,
            save_timer: None,
            direction: PREVIEW_DIRECTION,
            wardrobe_disabled: false,
            collectible_info: false,
            open: false,
            changed: true,
            preview_changed: true,
            hot_looks_viewed: false,
            effects: EditorEffects::default(),
        }
    }

    pub fn figure(&self) -> &EditorFigure {
        &self.figures[self.gender as usize]
    }

    fn figure_mut(&mut self) -> &mut EditorFigure {
        self.preview_changed = true;
        &mut self.figures[self.gender as usize]
    }

    pub fn club_level(&self) -> i32 {
        if self.club_member_level != 0 { self.club_member_level } else { self.session_club }
    }

    pub fn has_nft_outfit(&self) -> bool {
        self.nfts.current_token.is_some()
    }

    fn rules<'a>(&self, session: &Session<'a>) -> Rules<'a> {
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

    pub fn default_colour(data: &FigureData, kind: PartKind, club_level: i32) -> i32 {
        let Some(set_type) = data.set_type(kind) else { return -1 };
        data.palette_colors(set_type.palette).iter().find(|c| c.selectable && club_level >= c.club).map_or(-1, |c| c.id as i32)
    }

    fn with_generation<T>(&mut self, session: &Session, f: impl FnOnce(&mut Vec<PartsModel>, &Generation, &mut Grid) -> T) -> T {
        let rules = self.rules(session);
        let club = self.club_level();
        let data = session.data;
        let default_colour = move |kind: PartKind| Self::default_colour(data, kind, club);
        let figure = self.figures[self.gender as usize].clone();
        let generation = Generation { data, rules, figure: &figure, default_colour: &default_colour };
        f(&mut self.parts, &generation, &mut self.grid)
    }

    pub fn open(&mut self, session: &Session, figure: &str, gender: &str) {
        self.session_club = session.club_level;
        self.side_enabled = true;
        if !self.open {
            self.open = true;
        }
        if self.current.is_none() {
            self.view_update(session);
        }
        self.set_view_to_category(session, Tab::Generic);
        self.load_avatar(session, figure, gender, session.club_level);
        self.changed = true;
    }

    pub fn open_clothes(&mut self, session: &Session, figure: &str, gender: &str) {
        self.session_club = session.club_level;
        self.side_enabled = false;
        self.open = true;
        self.view_update(session);
        self.set_view_to_category(session, Tab::Torso);
        self.load_avatar(session, figure, gender, NO_CLUB);
        self.changed = true;
    }

    pub fn close(&mut self) {
        self.figures[self.gender as usize].effect = self.effects.last_activated();
        self.preview_changed = true;
        self.open = false;
    }

    pub fn load_avatar(&mut self, session: &Session, figure: &str, gender: &str, club_level: i32) {
        let gender = Gender::or_male(gender);
        self.club_member_level = club_level;
        self.figures[gender as usize].load(figure, gender);
        self.preview_changed = true;
        let mut changed = false;
        if gender != self.gender {
            self.set_gender(session, gender);
            changed = true;
        }
        if self.figure_string != figure {
            self.figure_string = figure.to_string();
            changed = true;
        }
        if changed {
            self.reset_parts();
        }
        self.view_update(session);
    }

    pub fn set_gender(&mut self, session: &Session, gender: Gender) {
        if self.gender == gender {
            return;
        }
        self.gender = gender;
        self.preview_changed = true;
        self.reset_parts();
        self.view_update(session);
    }

    fn reset_parts(&mut self) {
        for model in &mut self.parts {
            model.reset();
        }
        self.reset_effects();
        self.changed = true;
    }

    pub fn reset_effects(&mut self) {
        let gender = self.gender as usize;
        if self.effects.reset(&mut self.figures[gender].effect) {
            self.preview_changed = true;
        }
        self.changed = true;
    }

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

    pub fn update(&mut self, session: &Session) {
        self.reset_parts();
        self.wardrobe.reset();
        self.view_update(session);
    }

    pub fn set_rights(&mut self, session: &Session, club: i32) {
        self.club_member_level = if club != 0 { VIP } else { 0 };
        self.update(session);
    }

    fn view_update(&mut self, session: &Session) {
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

    fn save_current_part(figure: &mut EditorFigure, kind: PartKind, data: &CategoryData) {
        if let Some(part) = data.current_part() {
            figure.save_part(kind, part.id(), data.selected_color_ids().unwrap_or_default());
        }
    }

    fn strip_club_items(&mut self) {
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

    pub fn toggle_wardrobe(&mut self, session: &Session) {
        if self.side == Side::Wardrobe {
            self.show_wardrobe_on_update = false;
            self.set_side(session, Side::Nothing);
        } else {
            self.set_side(session, Side::Wardrobe);
        }
    }

    fn set_side(&mut self, session: &Session, side: Side) {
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

    fn verify_club(&mut self) -> bool {
        if self.session_club >= CLUB {
            return true;
        }
        self.requests.push(Request::ClubCenter);
        false
    }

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

    fn load_fallback(&mut self, session: &Session) {
        let Some((figure, gender)) = self.nfts.fallback.clone().filter(|(f, _)| !f.is_empty()) else { return };
        let club = self.club_member_level;
        self.load_avatar(session, &figure, &gender, club);
    }

    fn load_rollback(&mut self, session: &Session) {
        if self.set_nft.is_some() {
            let (figure, gender) = self.saved.clone();
            let club = self.club_member_level;
            self.load_avatar(session, &figure, gender.code(), club);
        }
    }

    fn load_nft_figure(&mut self, session: &Session) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::figure_container::{CHEST, HAIR, HEAD};

    const DATA: &str = r#"{"figuredata":{"colors":{"palette":[
        {"id":1,"color":[{"id":1,"index":0,"club":0,"selectable":1,"content":"FFCB98"},{"id":7,"index":1,"club":0,"selectable":1,"content":"F5DA88"},{"id":8,"index":2,"club":2,"selectable":1,"content":"AA0000"}]},
        {"id":3,"color":[{"id":66,"index":0,"club":0,"selectable":1,"content":"111111"},{"id":70,"index":1,"club":2,"selectable":1,"content":"222222"}]}]},
        "sets":{"settype":[
            {"type":"hd","paletteid":1,"mand_m_0":1,"mand_m_1":1,"mand_f_0":1,"mand_f_1":1,"set":[
                {"id":180,"gender":"M","club":0,"selectable":1,"part":{"type":"hd","id":1,"colorindex":1}},
                {"id":185,"gender":"M","club":0,"selectable":1,"part":{"type":"hd","id":2,"colorindex":1}},
                {"id":600,"gender":"F","club":0,"selectable":1,"part":{"type":"hd","id":1,"colorindex":1}}]},
            {"type":"ch","paletteid":3,"mand_m_0":1,"mand_m_1":0,"mand_f_0":1,"mand_f_1":1,"set":[
                {"id":215,"gender":"M","club":0,"selectable":1,"part":{"type":"ch","id":215,"colorindex":1}},
                {"id":220,"gender":"U","club":2,"selectable":1,"part":{"type":"ch","id":220,"colorindex":1}}]},
            {"type":"hr","paletteid":3,"set":[{"id":100,"gender":"U","club":0,"selectable":1,"part":{"type":"hr","id":100,"colorindex":1}}]}]}}}"#;

    fn session(data: &FigureData, club: i32) -> Session<'_> {
        Session { data, club_level: club, membership: Membership { club: club >= 1, vip: club >= 2 }, owned_sets: &[] }
    }

    fn editor() -> Editor {
        Editor::new(Config { dimmed: true, club_items_first: true, sellable_support: false, wardrobe_slots: 14, clothes_page: None })
    }

    #[test]
    fn opening_loads_the_own_figure_on_the_generic_tab_with_the_wardrobe() {
        let data = FigureData::parse_json(DATA).unwrap();
        let s = session(&data, 2);
        let mut e = editor();
        e.open(&s, "hd-185-7.ch-215-66.hr-100-66", "M");
        assert_eq!(e.current, Some(Tab::Generic));
        assert_eq!(e.side, Side::Wardrobe);
        assert_eq!(e.requests, vec![Request::GetWardrobe]);
        assert_eq!(e.grid.content, Some(GridContent::Parts(PartsTab::Generic, HEAD)));
        let heads = e.parts[0].category(HEAD).unwrap();
        assert_eq!(heads.current_part().map(|p| p.id()), Some(185));
        assert_eq!(e.grid.palettes, [true, false]);
        e.toggle_wardrobe(&s);
        assert_eq!(e.side, Side::Nothing);
    }

    #[test]
    fn picking_parts_and_colours_edits_the_figure() {
        let data = FigureData::parse_json(DATA).unwrap();
        let s = session(&data, 2);
        let mut e = editor();
        e.open(&s, "hd-185-7.ch-215-66.hr-100-66", "M");
        e.select_tab(&s, Tab::Torso);
        assert_eq!(e.grid.content, Some(GridContent::Parts(PartsTab::Torso, CHEST)));
        let index = e.parts[2].category(CHEST).unwrap().parts.iter().position(|p| p.id() == 220).unwrap();
        assert!(e.select_part(index));
        assert_eq!(e.figure().figure_string(), "hd-185-7.ch-220-66.hr-100-66");
        e.select_color(0, 1);
        assert_eq!(e.figure().figure_string(), "hd-185-7.ch-220-70.hr-100-66");
        e.select_part(0);
        assert_eq!(e.figure().figure_string(), "hd-185-7.hr-100-66");
        e.select_sub_tab(PartsTab::Head, "tab_hair");
        e.select_tab(&s, Tab::Head);
        assert_eq!(e.grid.content, Some(GridContent::Parts(PartsTab::Head, HAIR)));
        assert!(e.save(&s));
        assert_eq!(e.requests.last(), Some(&Request::UpdateFigure { figure: "hd-185-7.hr-100-66".into(), gender: Gender::Male }));
        assert!(!e.open && !e.save_enabled);
        e.tick(SAVE_TIMEOUT);
        assert!(e.save_enabled);
    }

    #[test]
    fn club_parts_open_the_club_center_for_members_without_club() {
        let data = FigureData::parse_json(DATA).unwrap();
        let s = session(&data, 0);
        let mut e = editor();
        e.open(&s, "hd-185-7.ch-215-66", "M");
        e.select_tab(&s, Tab::Torso);
        let index = e.parts[2].category(CHEST).unwrap().parts.iter().position(|p| p.id() == 220).unwrap();
        e.select_part(index);
        assert_eq!(e.requests.last(), Some(&Request::ClubCenter));
        assert_eq!(e.figure().part_set_id(CHEST), 215);
        e.store_outfit(1);
        assert_eq!(e.requests.last(), Some(&Request::ClubCenter));
    }

    #[test]
    fn switching_gender_shows_the_other_default_figure() {
        let data = FigureData::parse_json(DATA).unwrap();
        let s = session(&data, 2);
        let mut e = editor();
        e.open(&s, "hd-185-7", "M");
        e.set_gender(&s, Gender::Female);
        assert_eq!(e.figure().figure_string(), "hr-515-33.hd-600-1.ch-635-70.lg-716-66-62.sh-735-68");
        assert_eq!(e.parts[0].category(HEAD).unwrap().current_part().map(|p| p.id()), Some(600));
    }

    #[test]
    fn wardrobe_slots_store_and_wear_outfits() {
        let data = FigureData::parse_json(DATA).unwrap();
        let s = session(&data, 2);
        let mut e = editor();
        e.open(&s, "hd-185-7", "M");
        e.store_outfit(3);
        assert_eq!(e.requests.last(), Some(&Request::SaveWardrobe { slot: 3, figure: "hd-185-7".into(), gender: Gender::Male }));
        e.receive_wardrobe(&[OutfitData { slot: 4, figure: "hd-600-1".into(), gender: "F".into() }], s.membership);
        e.wear_outfit(&s, 4);
        assert_eq!((e.gender, e.figure().figure_string()), (Gender::Female, "hd-600-1".to_string()));
    }
}
