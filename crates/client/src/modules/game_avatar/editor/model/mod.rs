mod outfits;
mod rights;
mod saving;
mod selection;

use avatar::figure::FigureData;
use avatar::kind::PartKind;
use proto::messages::NftWardrobeItem;

use super::effects::EditorEffects;
use super::figure::{EditorFigure, Gender, PREVIEW_DIRECTION};
use super::parts::{Generation, PartsModel, PartsTab, Tab, TabImage};
use super::wardrobe::{HotLooks, Membership, Nfts, Wardrobe};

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

    pub fn update(&mut self, session: &Session) {
        self.reset_parts();
        self.wardrobe.reset();
        self.view_update(session);
    }
}

#[cfg(test)]
mod tests {
    use super::saving::SAVE_TIMEOUT;
    use super::*;
    use crate::imaging::figure_container::{CHEST, HAIR, HEAD};
    use proto::messages::OutfitData;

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
