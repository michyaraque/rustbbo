use assets::gamedata::Gamedata;
use proto::messages::ChestStorage;
use render::Quad;
use ui::layout::Node;

use super::super::storage::{Group, POSTER, matches};
use super::{ChestWindow, GRID, ITEM_GRID, ITEM_PREFIX, Look, PREVIEW};
use crate::imaging::item_overlay;

const ICON_PREFIX: &str = "chest_icon_";
const ITEM_COLOR: u32 = 0xCB_CB_CB;
const ITEM_HOVER_COLOR: u32 = 0xD6_D6_D6;
const MISSING_NAME: &str = "(missing item name)";

pub(super) struct Icon {
    pub(super) key: u32,
    pub(super) slot: String,
    pub(super) quads: Vec<Quad>,
    serial: Option<i32>,
}

fn item_name(gamedata: &Gamedata, storage: &ChestStorage) -> String {
    let item = &storage.item_type;
    if item.is_wall_item && storage.special_type == POSTER && !item.legacy_poster_id.is_empty() {
        return gamedata.texts.get(&format!("poster_{}_name", item.legacy_poster_id)).unwrap_or_default();
    }
    let kind = if item.is_wall_item { gamedata.furnidata.wall(item.type_id) } else { gamedata.furnidata.floor(item.type_id) };
    kind.map_or_else(|| MISSING_NAME.to_string(), |k| k.name.to_string())
}

impl ChestWindow {
    pub(super) fn refresh_furni(&mut self, look: &Look) {
        let selected = self.storages.selected().map(|g| item_name(look.gamedata, g.sample()));
        self.window.show("placeholder_preview_image", selected.is_none());
        self.window.show(PREVIEW, selected.is_some());
        self.disable("withdraw_btn", selected.is_none() || !self.can_withdraw(look.rights));
        self.window.caption("furni_name", selected.unwrap_or_default());
        if let Some(preview) = self.window.node_mut(PREVIEW) {
            preview.kind = "bitmap".into();
        }
        self.refresh_search();
        self.rebuild_grid(look);
    }

    fn rebuild_grid(&mut self, look: &Look) {
        if !std::mem::take(&mut self.grid_dirty) {
            return;
        }
        let mut nodes = Vec::new();
        let mut icons = Vec::new();
        for group in self.storages.groups() {
            if !self.query.is_empty() && !matches(&item_name(look.gamedata, group.sample()), &self.query) {
                continue;
            }
            let icon = self.icons.iter().position(|i| i.key == group.key).map(|at| self.icons.swap_remove(at)).unwrap_or_else(|| Icon {
                key: group.key,
                slot: format!("{ICON_PREFIX}{}", group.key),
                quads: Vec::new(),
                serial: group.sample().data.unique_serial.map(|(serial, _)| serial).filter(|serial| *serial > 0),
            });
            nodes.push(self.item_node(look, group, &icon));
            icons.push(icon);
        }
        self.icons = icons;
        self.window.show("no_items_text", nodes.is_empty());
        if let Some(grid) = self.window.node_mut(GRID).and_then(|g| g.find_tag_mut(ITEM_GRID)) {
            grid.children = nodes;
        }
        self.outline();
    }

    fn item_node(&self, look: &Look, group: &Group, icon: &Icon) -> Node {
        let mut node = self.template.clone();
        node.name = format!("{ITEM_PREFIX}{}", group.key).into();
        if let Some(image) = node.find_mut("furni_icon") {
            image.kind = "bitmap".into();
            image.name = icon.slot.clone().into();
        }
        if let Some(number) = node.find_mut("number_container") {
            number.visible = group.items.len() > 1;
        }
        if let Some(quantity) = node.find_mut("furni_quantity") {
            quantity.caption = group.items.len().to_string();
        }
        if let Some(background) = node.find_mut("unique_item_background_bitmap") {
            background.visible = icon.serial.is_some();
        }
        if let (Some(serial), Some(overlay)) = (icon.serial, node.find_mut("unique_item_overlay_container")) {
            item_overlay::limited(overlay, &look.ui.chests.limited_overlay.root, serial);
        }
        node
    }

    pub(super) fn outline(&mut self) {
        let selected = self.storages.selected().map(|g| g.key);
        for icon in &self.icons {
            let Some(node) = self.window.root.find_mut(&format!("{ITEM_PREFIX}{}", icon.key)) else { continue };
            if let Some(outline) = node.find_mut("outline_focus") {
                outline.visible = selected == Some(icon.key);
            }
            if let Some(border) = node.find_mut("border") {
                border.color = Some(if self.hovered == Some(icon.key) { ITEM_HOVER_COLOR } else { ITEM_COLOR });
            }
        }
    }

    pub fn select(&mut self, key: u32) {
        self.storages.select(key);
        self.outline();
    }
}
