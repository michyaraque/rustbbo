use ui::layout::Node;
use ui::skin::Rect;

use super::category::Category;
use super::{InventoryView, THUMB_NORMAL, THUMB_PREFIX, THUMB_UNSEEN};
use crate::imaging::item_overlay::{self, Mark};
use crate::modules::game_inventory::GRID;
use crate::modules::game_inventory::badges_ui::GRID as BADGE_GRID;
use crate::modules::game_inventory::furni_info::RentPeriod;
use crate::modules::game_inventory::model::Overlay;
use crate::modules::game_inventory::pages::{PageClick, Pages};

const THUMB_BLEND_NOT_AVAILABLE: f32 = 0.2;
const PAGES_GAP: i32 = 3;
const PAGES_MARGIN: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Empty,
    Content,
}

pub struct Thumb {
    pub name: String,
    pub slot: String,
    pub count: Option<i32>,
    pub selected: bool,
    pub recyclable: bool,
    pub unseen: bool,
    pub overlay: Option<Overlay>,
    pub rent: Option<RentPeriod>,
}

impl InventoryView {
    pub fn visible_thumbs(&self, category: Category, grid: &str, out: &mut Vec<usize>) {
        self.visible_ids(category, grid, THUMB_PREFIX, out);
    }

    pub fn visible_ids<T: std::str::FromStr>(&self, category: Category, grid: &str, prefix: &str, out: &mut Vec<T>) {
        fn walk<T: std::str::FromStr>(node: &Node, origin: (i32, i32), clip: Rect, prefix: &str, out: &mut Vec<T>) {
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            if let Some(id) = node.name.strip_prefix(prefix).and_then(|n| n.parse().ok()) {
                let seen = clip.intersect(r);
                if seen.w > 0 && seen.h > 0 {
                    out.push(id);
                }
                return;
            }
            for child in node.children.iter().filter(|c| c.visible) {
                walk(child, (r.x, r.y), clip, prefix, out);
            }
        }
        out.clear();
        let Some(clip) = self.tab_rect(category, grid) else { return };
        walk(&self.window.root, self.window.origin, clip, prefix, out);
    }

    pub fn thumb_node(&self, thumb: &Thumb) -> Node {
        let mut node = self.thumb.clone();
        node.name = thumb.name.clone().into();
        if let Some(border) = node.children.iter_mut().find(|c| &*c.kind == "border") {
            border.color = Some(if thumb.unseen { THUMB_UNSEEN } else { THUMB_NORMAL });
        }
        if let Some(bitmap) = node.find_mut("bitmap") {
            bitmap.name = thumb.slot.clone().into();
            bitmap.blend = if thumb.count.is_some_and(|c| c <= 0) { THUMB_BLEND_NOT_AVAILABLE } else { 1.0 };
        }
        if let Some(n) = node.find_mut("number_container") {
            n.visible = thumb.count.is_some_and(|c| c >= 2);
        }
        if let Some(n) = node.find_mut("number") {
            n.caption = thumb.count.map(|c| c.to_string()).unwrap_or_default();
        }
        if let Some(n) = node.find_mut("outline") {
            n.visible = thumb.selected;
        }
        if let Some(n) = node.find_mut("recyclable_container") {
            n.visible = thumb.recyclable;
        }
        if let (Some(period), Some(state)) = (thumb.rent, node.find_mut("rent_state")) {
            state.visible = true;
            state.vars.insert("asset_uri".into(), period.asset().into());
        }
        if let Some(overlay) = thumb.overlay {
            self.add_overlay(&mut node, overlay);
        }
        node
    }

    fn add_overlay(&self, thumb: &mut Node, overlay: Overlay) {
        let (color, contents) = match overlay {
            Overlay::Item(mark @ Mark::Rarity(_)) => return self.overlays.mark_named(thumb, "rarity_item_overlay_container", Some(mark)),
            Overlay::Item(mark) => {
                if let Some(background) = thumb.find_mut("unique_item_background_bitmap") {
                    background.visible = true;
                }
                return self.overlays.mark_named(thumb, "unique_item_overlay_container", Some(mark));
            }
            Overlay::FurniChest(contents) => ("brown", contents),
            Overlay::CoinsChest(contents) => ("gold", contents),
        };
        if let Some(background) = thumb.find_mut("chest_background_bitmap") {
            background.visible = true;
            background.vars.insert("asset_uri".into(), format!("chest_overlay_{color}_background").into());
        }
        if let Some(widget) = thumb.find_mut("chest_overlay_container") {
            item_overlay::chest(widget, &self.chest, color, contents);
        }
    }

    pub fn set_pages(&mut self, category: Category, pages: Pages, hovered: Option<PageClick>) {
        let template = std::mem::take(&mut self.page);
        let row = self.pages_mut(category).map(|list| {
            pages.fill(list, &template, hovered);
            (list.rect, list.visible)
        });
        self.page = template;
        let grid = if category == Category::Badges { BADGE_GRID } else { GRID };
        if let (Some((row, paged)), Some(grid)) = (row, self.tab_node_mut(category, grid)) {
            let bottom = if paged { row.y - PAGES_GAP } else { row.y + row.h - PAGES_MARGIN };
            grid.resize(grid.rect.w, bottom - grid.rect.y);
        }
    }

    pub fn mark_pages(&mut self, category: Category, pages: Pages, hovered: Option<PageClick>) {
        if let Some(list) = self.pages_mut(category) {
            pages.mark(list, hovered);
        }
    }

    pub fn scroll_to_top(&mut self, category: Category, grid: &str) {
        if let Some(grid) = self.tab_node_mut(category, grid).and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.scroll = 0;
        }
    }

    pub fn set_grid(&mut self, category: Category, grid: &str, thumbs: &[Thumb]) {
        let nodes: Vec<Node> = thumbs.iter().map(|t| self.thumb_node(t)).collect();
        if let Some(grid) = self.tab_node_mut(category, grid).and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = nodes;
        }
        self.window.arrange();
    }
}
