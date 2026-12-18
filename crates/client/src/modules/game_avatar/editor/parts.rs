use avatar::figure::FigureData;
use avatar::kind::PartKind;

use super::category::{CategoryData, Rules, generate};
use super::figure::{
    CHEST, CHEST_ACCESSORY, CHEST_PRINT, COAT_CHEST, EYE_ACCESSORY, EditorFigure, FACE_ACCESSORY, HAIR, HEAD, HEAD_ACCESSORY,
    HEAD_ACCESSORY_EXTRA, LEGS, MISC, PET, SHOES, WAIST_ACCESSORY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Generic,
    Head,
    Torso,
    Legs,
    Misc,
    HotLooks,
    Effects,
    Nfts,
}

impl Tab {
    pub const ALL: [Tab; 8] = [Tab::Generic, Tab::Head, Tab::Torso, Tab::Legs, Tab::Misc, Tab::HotLooks, Tab::Effects, Tab::Nfts];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Generic => "generic",
            Tab::Head => "head",
            Tab::Torso => "torso",
            Tab::Legs => "legs",
            Tab::Misc => "misc",
            Tab::HotLooks => "hotlooks",
            Tab::Effects => "effects",
            Tab::Nfts => "nfts",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn container(self) -> String {
        format!("{}_content", self.name())
    }

    pub fn parts(self) -> Option<PartsTab> {
        match self {
            Tab::Generic => Some(PartsTab::Generic),
            Tab::Head => Some(PartsTab::Head),
            Tab::Torso => Some(PartsTab::Torso),
            Tab::Legs => Some(PartsTab::Legs),
            Tab::Misc => Some(PartsTab::Misc),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartsTab {
    Generic,
    Head,
    Torso,
    Legs,
    Misc,
}

pub const TAB_BOY: &str = "tab_boy";
pub const TAB_GIRL: &str = "tab_girl";

impl PartsTab {
    pub const ALL: [PartsTab; 5] = [PartsTab::Generic, PartsTab::Head, PartsTab::Torso, PartsTab::Legs, PartsTab::Misc];

    pub fn tab(self) -> Tab {
        match self {
            PartsTab::Generic => Tab::Generic,
            PartsTab::Head => Tab::Head,
            PartsTab::Torso => Tab::Torso,
            PartsTab::Legs => Tab::Legs,
            PartsTab::Misc => Tab::Misc,
        }
    }

    fn kinds(self) -> &'static [PartKind] {
        match self {
            PartsTab::Generic => &[HEAD],
            PartsTab::Head => &[HAIR, HEAD_ACCESSORY, HEAD_ACCESSORY_EXTRA, EYE_ACCESSORY, FACE_ACCESSORY],
            PartsTab::Torso => &[COAT_CHEST, CHEST, CHEST_ACCESSORY, CHEST_PRINT],
            PartsTab::Legs => &[LEGS, SHOES, WAIST_ACCESSORY],
            PartsTab::Misc => &[PET, MISC],
        }
    }

    fn default_kind(self) -> PartKind {
        match self {
            PartsTab::Generic => HEAD,
            PartsTab::Head => HAIR,
            PartsTab::Torso => CHEST,
            PartsTab::Legs => LEGS,
            PartsTab::Misc => PET,
        }
    }

    pub fn sub_tabs(self) -> &'static [(&'static str, PartKind)] {
        match self {
            PartsTab::Generic => &[],
            PartsTab::Head => &[
                ("tab_hair", HAIR),
                ("tab_hat", HEAD_ACCESSORY),
                ("tab_accessories", HEAD_ACCESSORY_EXTRA),
                ("tab_eyewear", EYE_ACCESSORY),
                ("tab_masks", FACE_ACCESSORY),
            ],
            PartsTab::Torso => {
                &[("tab_shirt", CHEST), ("tab_jacket", COAT_CHEST), ("tab_prints", CHEST_PRINT), ("tab_accessories", CHEST_ACCESSORY)]
            }
            PartsTab::Legs => &[("tab_pants", LEGS), ("tab_shoes", SHOES), ("tab_belts", WAIST_ACCESSORY)],
            PartsTab::Misc => &[("tab_pets", PET), ("tab_misc", MISC)],
        }
    }

    pub fn tab_name(self, kind: PartKind) -> Option<&'static str> {
        self.sub_tabs().iter().find(|(_, k)| *k == kind).map(|(n, _)| *n)
    }

    pub fn kind_of(self, tab_name: &str) -> Option<PartKind> {
        self.sub_tabs().iter().find(|(n, _)| *n == tab_name).map(|(_, k)| *k)
    }

    pub fn hover_tabs(self) -> &'static [&'static str] {
        match self {
            PartsTab::Generic => &[TAB_BOY, TAB_GIRL],
            PartsTab::Head => &["tab_hair", "tab_hat", "tab_accessories", "tab_eyewear", "tab_masks"],
            PartsTab::Torso => &["tab_jacket", "tab_prints", "tab_shirt", "tab_accessories"],
            PartsTab::Legs => &["tab_pants", "tab_shoes", "tab_belts"],
            PartsTab::Misc => &["tab_pets", "tab_misc"],
        }
    }
}

pub struct Generation<'a> {
    pub data: &'a FigureData,
    pub rules: Rules<'a>,
    pub figure: &'a EditorFigure,
    pub default_colour: &'a dyn Fn(PartKind) -> i32,
}

impl Generation<'_> {
    pub fn colour_ids(&self, kind: PartKind) -> Vec<i32> {
        self.figure.colour_ids(kind, || (self.default_colour)(kind))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabImage {
    pub tab: PartsTab,
    pub name: &'static str,
    pub active: bool,
}

pub struct PartsModel {
    pub tab: PartsTab,
    initialized: bool,
    categories: Vec<(PartKind, CategoryData)>,
    view_initialized: bool,
    has_view: bool,
    pub current: Option<PartKind>,
    pub current_tab_name: Option<&'static str>,
}

impl PartsModel {
    pub fn new(tab: PartsTab) -> Self {
        Self {
            tab,
            initialized: false,
            categories: Vec::new(),
            view_initialized: false,
            has_view: false,
            current: None,
            current_tab_name: None,
        }
    }

    pub fn reset(&mut self) {
        self.initialized = false;
        self.categories.clear();
        self.view_initialized = false;
        self.current_tab_name = None;
        self.current = if self.tab == PartsTab::Generic { Some(HEAD) } else { None };
    }

    pub fn category(&self, kind: PartKind) -> Option<&CategoryData> {
        self.categories.iter().find(|(k, _)| *k == kind).map(|(_, d)| d)
    }

    pub fn category_mut(&mut self, kind: PartKind) -> Option<&mut CategoryData> {
        self.categories.iter_mut().find(|(k, _)| *k == kind).map(|(_, d)| d)
    }

    pub fn categories(&self) -> impl Iterator<Item = &CategoryData> {
        self.categories.iter().map(|(_, d)| d)
    }

    pub fn categories_mut(&mut self) -> impl Iterator<Item = (PartKind, &mut CategoryData)> {
        self.categories.iter_mut().map(|(k, d)| (*k, d))
    }

    pub fn ensure(&mut self, generation: &Generation) -> Option<usize> {
        if self.initialized {
            return None;
        }
        let mut shown = None;
        for &kind in self.tab.kinds() {
            if self.category(kind).is_some() {
                continue;
            }
            let colours = generation.colour_ids(kind);
            let Some(mut data) = generate(generation.data, kind, &colours, generation.rules) else { continue };
            data.select_part_id(generation.figure.part_set_id(kind));
            data.select_color_ids(&colours);
            if self.tab != PartsTab::Generic && self.has_view {
                shown = Some(colours.len());
            }
            self.categories.push((kind, data));
        }
        if self.tab == PartsTab::Misc {
            for kind in [PET, MISC] {
                if self.category(kind).is_none() {
                    self.categories.push((kind, CategoryData::new(Vec::new(), Vec::new())));
                }
            }
        }
        self.initialized = true;
        self.has_view = true;
        shown
    }

    pub fn show(&mut self, images: &mut Vec<TabImage>) -> Option<PartKind> {
        if !self.view_initialized {
            self.view_initialized = true;
            if self.tab != PartsTab::Generic && self.current.is_none() {
                self.switch(self.tab.default_kind(), images);
            }
            if self.tab == PartsTab::Generic && self.current.is_none() {
                self.current = Some(HEAD);
            }
        }
        if let Some(kind) = self.current {
            self.switch(kind, images);
        }
        self.current
    }

    pub fn switch(&mut self, kind: PartKind, images: &mut Vec<TabImage>) {
        if let Some(old) = self.current_tab_name {
            images.push(TabImage { tab: self.tab, name: old, active: false });
        }
        let name = self.tab.tab_name(kind);
        self.current_tab_name = name;
        self.current = Some(kind);
        if let Some(name) = name {
            images.push(TabImage { tab: self.tab, name, active: true });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_map_to_layout_names() {
        assert_eq!(Tab::from_name("hotlooks"), Some(Tab::HotLooks));
        assert_eq!(Tab::Torso.container(), "torso_content");
        assert_eq!(PartsTab::Torso.tab_name(CHEST_ACCESSORY), Some("tab_accessories"));
        assert_eq!(PartsTab::Head.kind_of("tab_accessories"), Some(HEAD_ACCESSORY_EXTRA));
        assert_eq!(PartsTab::Legs.kind_of("tab_shirt"), None);
    }

    #[test]
    fn showing_a_tab_starts_on_its_default_sub_category() {
        let mut model = PartsModel::new(PartsTab::Head);
        let mut images = Vec::new();
        assert_eq!(model.show(&mut images), Some(HAIR));
        let seen: Vec<(&str, bool)> = images.iter().map(|i| (i.name, i.active)).collect();
        assert_eq!(seen, vec![("tab_hair", true), ("tab_hair", false), ("tab_hair", true)]);
        images.clear();
        model.switch(EYE_ACCESSORY, &mut images);
        let seen: Vec<(&str, bool)> = images.iter().map(|i| (i.name, i.active)).collect();
        assert_eq!(seen, vec![("tab_hair", false), ("tab_eyewear", true)]);
        model.reset();
        images.clear();
        assert_eq!(model.show(&mut images), Some(HAIR));
        let mut body = PartsModel::new(PartsTab::Generic);
        assert_eq!(body.show(&mut images), Some(HEAD));
    }
}
