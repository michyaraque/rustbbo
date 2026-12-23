use std::cmp::Ordering;

use avatar::figure::{FigureData, PaletteColor};
use avatar::kind::PartKind;

use super::figure::{Gender, HEAD};

pub const MAX_COLOR_LAYERS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Part,
    Remove,
    GetMore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartSetInfo {
    pub id: u32,
    pub club: i32,
    pub sellable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartItem {
    pub kind: ItemKind,
    pub set: Option<PartSetInfo>,
    pub color_layers: u8,
    pub use_colors: bool,
    pub disabled: bool,
    pub selected: bool,
    pub colors: Vec<Option<PaletteColor>>,
}

impl PartItem {
    pub fn id(&self) -> i32 {
        self.set.map_or(-1, |s| s.id as i32)
    }

    fn special(kind: ItemKind) -> Self {
        Self { kind, set: None, color_layers: 0, use_colors: false, disabled: false, selected: false, colors: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorItem {
    pub color: PaletteColor,
    pub disabled: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CategoryData {
    pub parts: Vec<PartItem>,
    pub palettes: Vec<Vec<ColorItem>>,
    selected_part: Option<usize>,
    palette_indexes: Vec<Option<usize>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    pub gender: Gender,
    pub club_level: i32,
    pub dimmed: bool,
    pub club_items_first: bool,
    pub sellable_support: bool,
    pub owned_sets: &'a [i32],
    pub development: bool,
}

pub fn generate(data: &FigureData, kind: PartKind, current_colors: &[i32], rules: Rules) -> Option<CategoryData> {
    let set_type = data.set_type(kind)?;
    let palette = data.palette_colors(set_type.palette);
    if !data.has_palette(set_type.palette) {
        return None;
    }
    let mut palettes: Vec<Vec<ColorItem>> = vec![Vec::new(); MAX_COLOR_LAYERS];
    let mut wearing: Vec<Option<PaletteColor>> = vec![None; current_colors.len()];
    for color in palette.iter().filter(|c| c.selectable && (rules.dimmed || rules.club_level >= c.club)) {
        for layer in palettes.iter_mut() {
            layer.push(ColorItem { color: *color, disabled: rules.club_level < color.club, selected: false });
        }
        if kind != HEAD {
            for (slot, id) in wearing.iter_mut().zip(current_colors) {
                if color.id as i32 == *id {
                    *slot = Some(*color);
                }
            }
        }
    }
    let mut parts = Vec::new();
    let mandatory_level = if rules.dimmed { 2 } else { rules.club_level };
    if !data.mandatory_kinds(rules.gender.set_gender(), mandatory_level).any(|k| k == kind) {
        parts.push(PartItem::special(ItemKind::Remove));
    }
    let use_colors = kind != HEAD;
    for (&id, set) in &set_type.sets {
        let listed = set.selectable && rules.gender.wears(set.gender) && (rules.dimmed || rules.club_level >= set.club);
        let owned = !set.sellable || rules.owned_sets.contains(&(id as i32)) || rules.development;
        if listed && owned {
            let color_layers = set.parts.iter().map(|p| p.color_index).max().unwrap_or(0);
            parts.push(PartItem {
                kind: ItemKind::Part,
                set: Some(PartSetInfo { id, club: set.club, sellable: set.sellable }),
                color_layers,
                use_colors,
                disabled: rules.club_level < set.club,
                selected: false,
                colors: wearing.clone(),
            });
        }
    }
    parts.sort_by(if rules.club_items_first { order_by_club_desc } else { order_by_club_asc });
    if rules.sellable_support {
        parts.push(PartItem::special(ItemKind::GetMore));
    }
    for layer in palettes.iter_mut() {
        layer.sort_by(order_palette_by_club);
    }
    Some(CategoryData::new(parts, palettes))
}

fn order_by_club_asc(a: &PartItem, b: &PartItem) -> Ordering {
    let (ca, cb) = (a.set.map_or(-1, |s| s.club as i64), b.set.map_or(-1, |s| s.club as i64));
    let (sa, sb) = (a.set.is_some_and(|s| s.sellable), b.set.is_some_and(|s| s.sellable));
    if sa && !sb {
        Ordering::Greater
    } else if (sb && !sa) || ca < cb {
        Ordering::Less
    } else if ca > cb {
        Ordering::Greater
    } else {
        a.id().cmp(&b.id())
    }
}

fn order_by_club_desc(a: &PartItem, b: &PartItem) -> Ordering {
    let (ca, cb) = (a.set.map_or(i64::MAX, |s| s.club as i64), b.set.map_or(i64::MAX, |s| s.club as i64));
    let (sa, sb) = (a.set.is_some_and(|s| s.sellable), b.set.is_some_and(|s| s.sellable));
    if sa && !sb {
        Ordering::Greater
    } else if (sb && !sa) || ca > cb {
        Ordering::Less
    } else if ca < cb {
        Ordering::Greater
    } else {
        b.id().cmp(&a.id())
    }
}

fn order_palette_by_club(a: &ColorItem, b: &ColorItem) -> Ordering {
    a.color.club.cmp(&b.color.club).then(a.color.index.cmp(&b.color.index))
}

impl CategoryData {
    pub fn new(parts: Vec<PartItem>, palettes: Vec<Vec<ColorItem>>) -> Self {
        Self { parts, palettes, selected_part: None, palette_indexes: Vec::new() }
    }

    pub fn palette(&self, layer: usize) -> Option<&[ColorItem]> {
        self.palettes.get(layer).map(Vec::as_slice)
    }

    pub fn select_part_id(&mut self, id: i32) {
        if let Some(index) = self.parts.iter().position(|p| p.id() == id) {
            self.select_part_index(index as i32);
        }
    }

    pub fn select_part_index(&mut self, index: i32) -> Option<&PartItem> {
        if let Some(old) = self.selected_part.and_then(|i| self.parts.get_mut(i)) {
            old.selected = false;
        }
        let index = usize::try_from(index).ok().filter(|&i| i < self.parts.len())?;
        self.parts[index].selected = true;
        self.selected_part = Some(index);
        self.parts.get(index)
    }

    pub fn selected_part_index(&self) -> i32 {
        self.selected_part.map_or(-1, |i| i as i32)
    }

    pub fn current_part(&self) -> Option<&PartItem> {
        self.selected_part.and_then(|i| self.parts.get(i))
    }

    pub fn select_color_ids(&mut self, ids: &[i32]) {
        self.palette_indexes = vec![None; ids.len()];
        for layer in 0..self.palettes.len() {
            let wanted = match ids.get(layer) {
                Some(&id) => id,
                None => self.palettes[layer].first().map_or(0, |c| c.color.id as i32),
            };
            for index in 0..self.palettes[layer].len() {
                let hit = self.palettes[layer][index].color.id as i32 == wanted;
                if hit {
                    if self.palette_indexes.len() <= layer {
                        self.palette_indexes.resize(layer + 1, None);
                    }
                    self.palette_indexes[layer] = Some(index);
                }
                self.palettes[layer][index].selected = hit;
            }
        }
        self.update_part_colors();
    }

    pub fn select_color_index(&mut self, index: usize, layer: usize) -> Option<ColorItem> {
        if self.palettes.get(layer).is_none_or(|p| index >= p.len()) {
            return None;
        }
        let previous = self.palette_indexes.get(layer).copied().flatten().unwrap_or(0);
        if let Some(old) = self.palettes[layer].get_mut(previous) {
            old.selected = false;
        }
        if self.palette_indexes.len() <= layer {
            self.palette_indexes.resize(layer + 1, None);
        }
        self.palette_indexes[layer] = Some(index);
        self.palettes[layer][index].selected = true;
        self.update_part_colors();
        Some(self.palettes[layer][index])
    }

    pub fn current_color_index(&self, layer: usize) -> usize {
        self.palette_indexes.get(layer).copied().flatten().unwrap_or(0)
    }

    pub fn selected_color(&self, layer: usize) -> Option<ColorItem> {
        let palette = self.palette(layer)?;
        palette.get(self.current_color_index(layer)).copied()
    }

    pub fn selected_color_ids(&self) -> Option<Vec<i32>> {
        if self.palette_indexes.is_empty() || self.palettes.is_empty() {
            return None;
        }
        let fallback = self.palettes[0].first().map_or(0, |c| c.color.id as i32);
        let mut ids = Vec::new();
        for (layer, index) in self.palette_indexes.iter().enumerate() {
            let Some(palette) = self.palettes.get(layer).filter(|p| !p.is_empty()) else { continue };
            ids.push(index.and_then(|i| palette.get(i)).map_or(fallback, |c| c.color.id as i32));
        }
        let part = self.current_part()?;
        ids.truncate((part.color_layers as usize).max(1));
        Some(ids)
    }

    fn selected_colors(&self) -> Vec<Option<PaletteColor>> {
        (0..self.palette_indexes.len()).map(|layer| self.selected_color(layer).map(|c| c.color)).collect()
    }

    fn update_part_colors(&mut self) {
        let colors = self.selected_colors();
        for part in &mut self.parts {
            part.colors.clone_from(&colors);
        }
    }

    pub fn has_club_selections_over(&self, level: i32) -> bool {
        self.selected_colors().iter().flatten().any(|c| c.club > level)
            || self.current_part().and_then(|p| p.set).is_some_and(|s| s.club > level)
    }

    pub fn has_invalid_sellable(&self, owned: &[i32]) -> bool {
        self.current_part().and_then(|p| p.set).is_some_and(|s| s.sellable && !owned.contains(&(s.id as i32)))
    }

    fn fall_back_to_first_part(&mut self) {
        if self.select_part_index(0).is_none_or(|p| p.set.is_none()) {
            self.select_part_index(1);
        }
    }

    pub fn strip_club_items_over(&mut self, level: i32) -> bool {
        if self.current_part().and_then(|p| p.set).is_some_and(|s| s.club > level) {
            self.fall_back_to_first_part();
            return true;
        }
        false
    }

    pub fn strip_club_colors_over(&mut self, level: i32) -> bool {
        let selected = self.selected_colors();
        let Some(default) = self.palettes.first().and_then(|p| p.iter().find(|c| c.color.club <= level)).map(|c| c.color.id as i32) else {
            return false;
        };
        let mut changed = false;
        let ids: Vec<i32> = selected
            .iter()
            .map(|c| match c {
                Some(c) if c.club <= level => c.id as i32,
                _ => {
                    changed = true;
                    default
                }
            })
            .collect();
        if changed {
            self.select_color_ids(&ids);
        }
        changed
    }

    pub fn strip_invalid_sellable(&mut self, owned: &[i32]) -> bool {
        if self.has_invalid_sellable(owned) {
            self.fall_back_to_first_part();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::figure_container::{CHEST, HAIR};

    const DATA: &str = r#"<figuredata><colors>
        <palette id="1"><color id="10" index="1" club="0" selectable="1">FFCB98</color><color id="11" index="0" club="2" selectable="1">AA0000</color><color id="12" index="2" club="0" selectable="0">00AA00</color></palette>
        <palette id="3"><color id="61" index="5" club="0" selectable="1">111111</color><color id="62" index="3" club="2" selectable="1">222222</color><color id="63" index="4" club="0" selectable="1">333333</color></palette></colors><sets>
        <settype type="hd" paletteid="1" mand_m_0="1" mand_m_1="1" mand_f_0="1" mand_f_1="1">
            <set id="180" gender="M" club="0" selectable="1"><part type="hd" id="1" colorindex="1"/></set>
            <set id="600" gender="F" club="0" selectable="1"><part type="hd" id="1" colorindex="1"/></set></settype>
        <settype type="ch" paletteid="3" mand_m_0="1" mand_m_1="0" mand_f_0="1" mand_f_1="1">
            <set id="215" gender="M" club="0" selectable="1"><part type="ch" id="215" colorindex="1"/></set>
            <set id="220" gender="U" club="2" selectable="1"><part type="ch" id="220" colorindex="1"/><part type="ls" id="220" colorindex="2"/></set>
            <set id="230" gender="U" club="0" selectable="1" sellable="1"><part type="ch" id="230" colorindex="1"/></set>
            <set id="240" gender="F" club="0" selectable="1"><part type="ch" id="240" colorindex="1"/></set>
            <set id="250" gender="U" club="0" selectable="0"><part type="ch" id="250" colorindex="1"/></set></settype>
        <settype type="hr" paletteid="3">
            <set id="100" gender="U" club="0" selectable="1"><part type="hr" id="100" colorindex="1"/></set></settype></sets></figuredata>"#;

    fn data() -> FigureData {
        FigureData::parse(DATA).unwrap()
    }

    fn rules(gender: Gender, club_level: i32) -> Rules<'static> {
        Rules { gender, club_level, dimmed: true, club_items_first: true, sellable_support: true, owned_sets: &[], development: false }
    }

    fn ids(data: &CategoryData) -> Vec<i32> {
        data.parts.iter().map(PartItem::id).collect()
    }

    #[test]
    fn parts_are_listed_by_gender_club_and_ownership() {
        let data = data();
        let shirts = generate(&data, CHEST, &[61], rules(Gender::Male, 0)).unwrap();
        assert_eq!(ids(&shirts), vec![-1, 220, 215, -1]);
        assert_eq!((shirts.parts[0].kind, shirts.parts[3].kind), (ItemKind::Remove, ItemKind::GetMore));
        assert!(shirts.parts[1].disabled && !shirts.parts[2].disabled);
        assert_eq!(shirts.parts[1].color_layers, 2);
        assert_eq!(shirts.parts[2].colors, vec![data.palette_colors(3).first().copied()]);
        let owned = Rules { owned_sets: &[230], club_items_first: false, sellable_support: false, ..rules(Gender::Female, 2) };
        let shirts = generate(&data, CHEST, &[61], owned).unwrap();
        assert_eq!(ids(&shirts), vec![240, 220, 230]);
        let strict = Rules { dimmed: false, ..rules(Gender::Male, 0) };
        assert_eq!(ids(&generate(&data, CHEST, &[61], strict).unwrap()), vec![215, -1]);
    }

    #[test]
    fn palettes_hide_unselectable_colours_and_sort_by_club() {
        let data = data();
        let heads = generate(&data, HEAD, &[10], rules(Gender::Male, 0)).unwrap();
        assert_eq!(ids(&heads), vec![180, -1]);
        assert!(heads.parts[0].colors.iter().all(Option::is_none));
        assert!(!heads.parts[0].use_colors);
        let order: Vec<u32> = heads.palettes[0].iter().map(|c| c.color.id).collect();
        assert_eq!(order, vec![10, 11]);
        assert_eq!(heads.palettes.len(), MAX_COLOR_LAYERS);
        assert!(heads.palettes[1][1].disabled);
        let hair = generate(&data, HAIR, &[63], rules(Gender::Male, 2)).unwrap();
        let order: Vec<u32> = hair.palettes[0].iter().map(|c| c.color.id).collect();
        assert_eq!(order, vec![63, 61, 62]);
    }

    #[test]
    fn selections_follow_the_figure_and_slice_to_the_colour_layers() {
        let data = data();
        let mut shirts = generate(&data, CHEST, &[62, 63], rules(Gender::Male, 2)).unwrap();
        shirts.select_part_id(215);
        shirts.select_color_ids(&[62, 63]);
        assert_eq!(shirts.selected_color_ids(), Some(vec![62]));
        shirts.select_part_id(220);
        assert_eq!(shirts.selected_color_ids(), Some(vec![62, 63]));
        assert!(shirts.parts.iter().all(|p| p.colors.len() == 2));
        shirts.select_color_index(1, 1);
        assert_eq!(shirts.selected_color_ids(), Some(vec![62, 61]));
        assert_eq!(shirts.parts.iter().filter(|p| p.selected).count(), 1);
        let mut single = generate(&data, CHEST, &[61], rules(Gender::Male, 2)).unwrap();
        single.select_color_ids(&[61]);
        single.select_part_id(-1);
        assert_eq!(single.current_part().map(|p| p.kind), Some(ItemKind::Remove));
        assert_eq!(single.selected_color_ids(), Some(vec![61]));
    }

    #[test]
    fn club_items_and_colours_are_stripped_to_the_level() {
        let data = data();
        let mut shirts = generate(&data, CHEST, &[62], rules(Gender::Male, 2)).unwrap();
        shirts.select_part_id(220);
        shirts.select_color_ids(&[62]);
        assert!(shirts.has_club_selections_over(0));
        assert!(shirts.strip_club_items_over(0));
        assert_eq!(shirts.current_part().map(PartItem::id), Some(220));
        assert!(shirts.strip_club_colors_over(0));
        assert_eq!(shirts.selected_color(0).map(|c| c.color.id), Some(63));
        assert!(!shirts.strip_club_colors_over(0));
        let mut desc = generate(&data, CHEST, &[61], Rules { club_items_first: false, ..rules(Gender::Male, 2) }).unwrap();
        desc.select_part_id(220);
        assert!(desc.strip_club_items_over(0));
        assert_eq!(desc.current_part().map(PartItem::id), Some(215));
    }

    #[test]
    fn unowned_sellable_parts_are_invalid() {
        let data = data();
        let dev = Rules { development: true, ..rules(Gender::Male, 2) };
        let mut shirts = generate(&data, CHEST, &[61], dev).unwrap();
        shirts.select_part_id(230);
        assert!(shirts.has_invalid_sellable(&[]));
        assert!(!shirts.has_invalid_sellable(&[230]));
        assert!(shirts.strip_invalid_sellable(&[]));
        assert_ne!(shirts.current_part().map(PartItem::id), Some(230));
    }
}
