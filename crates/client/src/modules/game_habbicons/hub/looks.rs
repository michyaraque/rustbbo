use render::Quad;
use ui::layout::Node;

use super::super::progress::ProgressBar;
use super::page::rename_bitmap;
use super::targets::{Hover, Tab, TileRef};
use super::{BITMAP_SUFFIX, HubView, ITEMLIST, ROW_PREFIX, find_list};
use crate::habbicons::{ImageKey, Source, Variant, placed_quad, solid_quad};
use crate::host::State;

const FALLBACK_COLOR: u32 = 9408399;
const ROW_IDLE: u32 = 16313302;
const ROW_HOVER: u32 = 16773830;
const ROW_ACTIVE: u32 = 15781766;
const ROW_BORDER_IDLE: u32 = 15920341;
const ROW_BORDER_ACTIVE: u32 = 16777215;
const OWNED_BASE: [u32; 3] = [12833703, 13492146, 13952185];
const OWNED_OUTLINE: [u32; 3] = [10076534, 12376223, 13887677];
const LOCKED_BASE: [u32; 3] = [14735042, 15261385, 15458251];
const LOCKED_OUTLINE: [u32; 3] = [13944493, 15129800, 15392717];
const ROW_ICON_PREFIX: &str = "set_icon_";

impl HubView {
    pub(super) fn apply_looks(&mut self) {
        let hovered = self.hovered;
        let active = self.active;
        let selected = self.selected;
        if let Some(list) = find_list(&mut self.window.root, "set_rail_list", ITEMLIST) {
            for row in &mut list.children {
                let Some(id) = row.name.strip_prefix(ROW_PREFIX).and_then(|id| id.parse::<i32>().ok()) else { continue };
                let (is_active, is_hovered) = (selected == Some(id), hovered == Some(Hover::Row(id)));
                let background = if is_active {
                    ROW_ACTIVE
                } else if is_hovered {
                    ROW_HOVER
                } else {
                    ROW_IDLE
                };
                let border = if is_active || is_hovered { ROW_BORDER_ACTIVE } else { ROW_BORDER_IDLE };
                if let Some(bg) = row.find_mut("set_row_background") {
                    bg.color = Some(0xFF00_0000 | background);
                }
                row.color = Some(0xFF00_0000 | border);
            }
        }
        let tiles: Vec<(TileRef, bool)> = self.tile_refs().into_iter().map(|t| (t, self.entry(t).is_some_and(|e| e.owned))).collect();
        for (tile, owned) in tiles {
            let state = if active == Some(tile) {
                2
            } else if hovered == Some(Hover::Tile(tile)) {
                1
            } else {
                0
            };
            let (base, outline) =
                if owned { (OWNED_BASE[state], OWNED_OUTLINE[state]) } else { (LOCKED_BASE[state], LOCKED_OUTLINE[state]) };
            let Some(node) = self.window.root.find_mut(&tile.name()) else { continue };
            if let Some(bg) = node.find_mut("tile_background") {
                bg.color = Some(0xFF00_0000 | base);
            }
            if let Some(border) = node.find_mut("tile_border") {
                border.color = Some(0xFF00_0000 | outline);
            }
        }
    }

    pub(super) fn build_rows(&mut self, animate: bool) {
        let mut bars = Vec::new();
        let mut rows = Vec::new();
        for set in &self.album.sets {
            let mut row = self.templates.row.clone();
            row.visible = true;
            row.name = format!("{ROW_PREFIX}{}", set.collection_id).into();
            if let Some(t) = row.find_mut("set_row_title") {
                t.caption = set.title.clone();
            }
            if let Some(t) = row.find_mut("set_row_progress_text") {
                t.caption = format!("{} / {}", set.completed, set.total);
            }
            rename_bitmap(&mut row, "set_icon", format!("{ROW_ICON_PREFIX}{}", set.collection_id));
            let mut bar = self
                .row_bars
                .iter()
                .find(|(id, _)| *id == set.collection_id)
                .map(|(_, b)| *b)
                .or_else(|| row.find("set_row_progress_bar").map(ProgressBar::new))
                .unwrap_or_else(|| ProgressBar::new(&Node::default()));
            bar.set_ratio(set.progress(), animate);
            if let Some(n) = row.find_mut("set_row_progress_bar") {
                bar.apply(n);
            }
            bars.push((set.collection_id, bar));
            rows.push(row);
        }
        self.row_bars = bars;
        if let Some(list) = find_list(&mut self.window.root, "set_rail_list", ITEMLIST) {
            list.children = rows;
        }
    }

    pub(super) fn fill_slots(&mut self, state: &mut State) {
        self.slots.iter_mut().for_each(|(_, q)| q.clear());
        let mut used = 0;
        let white = state.screen.white;
        let mut push = |slots: &mut Vec<(String, Vec<Quad>)>, name: String, quad: Option<Quad>| {
            if used >= slots.len() {
                slots.push((String::new(), Vec::new()));
            }
            let slot = &mut slots[used];
            slot.0 = name;
            slot.1.extend(quad);
            used += 1;
        };
        let habbicons = &mut state.habbicons;
        let assets = &mut state.assets;
        let tiles = self.tile_refs();
        for tile in tiles {
            let Some(entry) = self.entry(tile) else { continue };
            let lit = entry.owned || entry.claimable;
            let name = format!("{}{BITMAP_SUFFIX}", tile.name());
            let variant = if lit { Variant::Full } else { Variant::Dimmed };
            let key = ImageKey::Habbicon { id: entry.habbicon_id, source: Source::Preview, variant };
            let quad = habbicons.library.image(assets, key).and_then(|tex| self.window.root.find(&name).map(|n| placed_quad(tex, n)));
            push(&mut self.slots, name, quad);
        }
        if self.tab == Tab::AllSets {
            for set in &self.album.sets {
                let name = format!("{ROW_ICON_PREFIX}{}", set.collection_id);
                let quad = set
                    .habbicons
                    .first()
                    .and_then(|first| habbicons.library.image(assets, ImageKey::preview(first.habbicon_id)))
                    .and_then(|tex| self.window.root.find(&name).map(|n| placed_quad(tex, n)));
                push(&mut self.slots, name, quad);
            }
            if let Some(reward) = self.selected_set().and_then(|s| s.reward.as_ref()) {
                let quad = match habbicons.library.image(assets, ImageKey::preview(reward.habbicon_id)) {
                    Some(tex) => self.window.root.find("reward_habbicon").map(|n| placed_quad(tex, n)),
                    None => Some(solid_quad(white, 40, 40, FALLBACK_COLOR)),
                };
                push(&mut self.slots, "reward_habbicon".into(), quad);
            }
        }
        self.slots.truncate(used.max(1));
    }
}
