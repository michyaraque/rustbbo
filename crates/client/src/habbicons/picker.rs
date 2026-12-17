use render::{Quad, TexRect};
use ui::layout::{Layout, Node};
use ui::window::Window;

use super::sections::{Section, Sections};
use super::store::Revisions;
use super::{Habbicons, ImageKey, placed_quad, solid_quad};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::host::State;
use crate::windows::WindowPainter;

const ITEMLIST: &str = "_ITEMLIST";
const LIST: &str = "habbicon_section_list";
const SECTION_TEMPLATE: &str = "habbicon_section_template";
const GRID: &str = "habbicon_grid";
const ICON: &str = "habbicon_icon";
const BACKGROUND: &str = "habbicon_item_bg";
const SEARCH_INPUT: &str = "habbicon_search_input";
const PLACEHOLDER: &str = "habbicon_search_placeholder";
const CLEAR: &str = "habbicon_search_clear_button";
const OPEN_HUB: &str = "habbicon_open_hub_button";
const EMPTY_VIEW: &str = "empty_view";
const TILE_PREFIX: &str = "hpick_";
const ICON_PREFIX: &str = "hpick_icon_";
const COUNTER: &str = "unseen_counter";
const SECTION_TITLE_HEIGHT: i32 = 20;
const SECTION_BOTTOM: i32 = 2;
const MIN_LIST_HEIGHT: i32 = 46;
const ICON_SIZE: i32 = 40;
pub const MAX_QUERY: usize = 24;

#[derive(Debug, Clone, Copy)]
pub struct PickerStyle {
    pub columns: usize,
    pub slot: i32,
    pub spacing: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub top_bar: i32,
    pub bottom_padding: i32,
    pub filled: u32,
    pub empty: u32,
    pub hover: u32,
    pub blends: Option<(f32, f32)>,
    pub colored_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerClick {
    Habbicon(i32),
    OpenHub,
    Clear,
    Search,
}

pub struct Picker {
    pub window: Window,
    style: PickerStyle,
    section: Node,
    item: Node,
    counter: Node,
    sections: Sections,
    shown: Vec<Section>,
    recent: Vec<i32>,
    tiles: Vec<(i32, u32)>,
    query: String,
    rendered: Option<String>,
    seen: Option<(Revisions, u32)>,
    recent_deferred: bool,
    sections_dirty: bool,
    layout_dirty: bool,
    hovered: Option<usize>,
    slots: Vec<(String, Vec<Quad>)>,
}

fn take_item(section: &mut Node) -> Node {
    section.find_mut(GRID).and_then(|g| (!g.children.is_empty()).then(|| g.children.remove(0))).unwrap_or_default()
}

impl Picker {
    pub fn new(layout: &Layout, counter: &Node, style: PickerStyle) -> Self {
        let mut root = layout.root.clone();
        let mut section = root.take(SECTION_TEMPLATE).unwrap_or_default();
        let item = take_item(&mut section);
        let mut window = Window::new(root);
        window.visible = false;
        let mut picker = Self {
            window,
            style,
            section,
            item,
            counter: counter.clone(),
            sections: Sections::default(),
            shown: Vec::new(),
            recent: Vec::new(),
            tiles: Vec::new(),
            query: String::new(),
            rendered: None,
            seen: None,
            recent_deferred: false,
            sections_dirty: true,
            layout_dirty: true,
            hovered: None,
            slots: Vec::new(),
        };
        picker.search_state(false);
        picker
    }

    pub fn visible(&self) -> bool {
        self.window.visible
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn show(&mut self) {
        self.window.visible = true;
        if std::mem::take(&mut self.recent_deferred) && !self.sections_dirty {
            self.layout_dirty = true;
        }
    }

    pub fn hide(&mut self, habbicons: &mut Habbicons, reset_unseen: bool) {
        if !self.window.visible {
            return;
        }
        self.window.visible = false;
        if reset_unseen {
            habbicons.store.reset_unseen();
            self.layout_dirty = true;
        }
    }

    pub fn set_query(&mut self, query: &str) {
        let query: String = query.chars().take(MAX_QUERY).collect();
        if query != self.query {
            self.query = query;
            self.layout_dirty = true;
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.window.visible && self.window.contains(x, y)
    }

    pub fn classify(&self, path: &[String]) -> Option<PickerClick> {
        for name in path.iter().rev() {
            let click = match name.as_str() {
                OPEN_HUB => Some(PickerClick::OpenHub),
                CLEAR => Some(PickerClick::Clear),
                SEARCH_INPUT | PLACEHOLDER => Some(PickerClick::Search),
                other => other
                    .strip_prefix(TILE_PREFIX)
                    .and_then(|k| k.parse::<usize>().ok())
                    .and_then(|k| self.tiles.get(k))
                    .filter(|(id, _)| *id > 0)
                    .map(|(id, _)| PickerClick::Habbicon(*id)),
            };
            if click.is_some() {
                return click;
            }
        }
        None
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let tile = if self.contains(x, y) {
            self.window.hit(x, y).and_then(|p| {
                p.iter().rev().find_map(|n| n.strip_prefix(TILE_PREFIX).and_then(|k| k.parse::<usize>().ok()))
            })
        } else {
            None
        };
        let tile = tile.filter(|&k| self.tiles.get(k).is_some_and(|(id, _)| *id > 0));
        if tile == self.hovered {
            return;
        }
        let style = self.style;
        for (k, color) in [(self.hovered, style.filled), (tile, style.hover)] {
            let Some(k) = k else { continue };
            if let Some(bg) = self.window.root.find_mut(&format!("{TILE_PREFIX}{k}")).and_then(|t| t.find_mut(BACKGROUND)) {
                bg.color = Some(color);
            }
        }
        self.hovered = tile;
        self.window.hover(x, y, false);
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) -> bool {
        self.contains(x, y) && self.window.scroll_at(x, y, -steps * 20)
    }

    fn search_state(&mut self, searching: bool) {
        self.window.show(PLACEHOLDER, !searching);
        self.window.show(CLEAR, searching);
    }

    fn observe(&mut self, habbicons: &Habbicons) {
        let seen = (habbicons.store.revisions(), habbicons.library.revision());
        let Some(before) = self.seen.replace(seen) else {
            self.recent = habbicons.store.recent().to_vec();
            self.sections_dirty = true;
            return;
        };
        let (now, assets) = seen;
        if before.0.owned != now.owned || before.0.shop != now.shop || before.1 != assets {
            self.recent = habbicons.store.recent().to_vec();
            self.sections_dirty = true;
            self.layout_dirty = true;
        }
        if before.0.recent != now.recent && self.recent != habbicons.store.recent() {
            self.recent = habbicons.store.recent().to_vec();
            if self.window.visible {
                self.recent_deferred = true;
            } else if !self.sections_dirty && self.sections.set_recent(&self.recent) {
                self.layout_dirty = true;
            }
        }
        if before.0.unseen != now.unseen && !self.window.visible {
            self.layout_dirty = true;
        }
    }

    pub fn refresh(&mut self, habbicons: &Habbicons, texts: &impl Fn(&str) -> Option<String>) -> bool {
        self.observe(habbicons);
        if self.recent_deferred && !self.window.visible {
            self.recent_deferred = false;
            if !self.sections_dirty && self.sections.set_recent(&self.recent) {
                self.layout_dirty = true;
            }
        }
        let query = self.query.to_lowercase();
        if self.rendered.as_deref() != Some(query.as_str()) {
            self.layout_dirty = true;
        }
        if !self.sections_dirty && !self.layout_dirty {
            return false;
        }
        if std::mem::take(&mut self.sections_dirty) {
            self.sections = Sections::build(&habbicons.store, &habbicons.library, &self.recent, texts);
        }
        self.shown = self.sections.visible(&query);
        self.build(habbicons);
        self.rendered = Some(query);
        self.layout_dirty = false;
        true
    }

    fn build(&mut self, habbicons: &Habbicons) {
        let style = self.style;
        self.tiles.clear();
        self.hovered = None;
        let mut nodes = Vec::with_capacity(self.shown.len());
        for section in &self.shown {
            let mut node = self.section.clone();
            node.visible = true;
            if let Some(title) = node.find_mut("section_title") {
                title.caption = section.title.clone();
            }
            let count = section.entries.len();
            let rows = count.div_ceil(style.columns).max(1);
            let mut tiles = Vec::with_capacity(rows * style.columns);
            for slot in 0..rows * style.columns {
                let entry = section.entries.get(slot).map(|&i| &self.sections.entries[i]);
                let k = self.tiles.len();
                self.tiles.push(entry.map_or((0, 0), |e| (e.id, e.color)));
                let mut tile = self.item.clone();
                tile.name = format!("{TILE_PREFIX}{k}").into();
                if let Some(icon) = tile.find_mut(ICON) {
                    icon.name = format!("{ICON_PREFIX}{k}").into();
                    icon.visible = entry.is_some();
                }
                if let Some(bg) = tile.find_mut(BACKGROUND) {
                    bg.color = Some(if entry.is_some() { style.filled } else { style.empty });
                    if let Some((filled, empty)) = style.blends {
                        bg.blend = if entry.is_some() { filled } else { empty };
                    }
                }
                if entry.is_some_and(|e| habbicons.store.is_unseen(e.id)) {
                    let mut counter = self.counter.clone();
                    counter.name = COUNTER.into();
                    counter.rect.x = tile.rect.w - counter.rect.w - 1;
                    counter.rect.y = 1;
                    if let Some(text) = counter.find_mut("count") {
                        text.caption = "1".into();
                    }
                    tile.children.push(counter);
                }
                tiles.push(tile);
            }
            let rows = rows as i32;
            let grid_height = rows * style.slot + (rows - 1) * style.spacing;
            if let Some(grid) = node.find_mut(GRID) {
                grid.children = tiles;
                grid.rect.h = grid_height;
            }
            node.rect.h = SECTION_TITLE_HEIGHT + grid_height + SECTION_BOTTOM;
            nodes.push(node);
        }
        let empty = nodes.is_empty();
        if let Some(list) = self.window.root.find_mut(LIST).and_then(|l| l.find_tag_mut(ITEMLIST)) {
            list.children = nodes;
        }
        self.search_state(!self.query.is_empty());
        self.window.show(EMPTY_VIEW, empty);
        self.window.arrange();
        self.update_height();
    }

    fn update_height(&mut self) {
        let style = self.style;
        let content = self.window.root.find(LIST).and_then(|l| l.find_tag(ITEMLIST)).map_or(0, |l| l.extent);
        let list_height = (content + 2).max(MIN_LIST_HEIGHT).min(style.max_height - style.top_bar - style.bottom_padding);
        let height = style.min_height.max(style.top_bar + list_height + style.bottom_padding);
        let width = self.window.root.rect.w;
        self.window.root.resize(width, height);
        if let Some(list) = self.window.root.find_mut(LIST) {
            let w = list.rect.w;
            list.resize(w, list_height);
        }
        self.window.arrange();
    }

    pub fn clear_unseen(&mut self, id: i32) {
        let tiles: Vec<usize> = self.tiles.iter().enumerate().filter(|(_, (t, _))| *t == id).map(|(k, _)| k).collect();
        for k in tiles {
            if let Some(tile) = self.window.root.find_mut(&format!("{TILE_PREFIX}{k}")) {
                tile.children.retain(|c| &*c.name != COUNTER);
            }
        }
    }

    pub fn set_input(&mut self, focused: bool) {
        if let Some(input) = self.window.node_mut(SEARCH_INPUT) {
            if input.caption != self.query {
                input.caption.clone_from(&self.query);
            }
            input.vars.insert("caret".into(), if focused { "true".into() } else { "false".into() });
        }
    }

    fn fill_slots(&mut self, habbicons: &mut Habbicons, assets: &mut AssetStore, white: TexRect) {
        self.slots.resize_with(self.tiles.len(), || (String::new(), Vec::new()));
        for (k, &(id, color)) in self.tiles.iter().enumerate() {
            let slot = &mut self.slots[k];
            slot.1.clear();
            if id <= 0 {
                continue;
            }
            if slot.0.is_empty() {
                slot.0 = format!("{ICON_PREFIX}{k}");
            }
            match habbicons.library.image(assets, ImageKey::preview(id)) {
                Some(tex) => {
                    if let Some(node) = self.window.root.find(&slot.0) {
                        slot.1.push(placed_quad(tex, node));
                    }
                }
                None if self.style.colored_fallback => slot.1.push(solid_quad(white, ICON_SIZE, ICON_SIZE, color)),
                None => {}
            }
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, overlay: &mut render::DrawList) {
        let white = state.screen.white;
        self.fill_slots(&mut state.habbicons, &mut state.assets, white);
        let slots: Vec<(&str, &[Quad])> = self.slots.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, overlay).with_bitmaps(&slots).window(&mut self.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_names_resolve_to_their_habbicons() {
        let mut picker = Picker::new(&Layout { name: "t".into(), root: Node::default() }, &Node::default(), SELECTOR_TEST);
        picker.tiles = vec![(7, 0), (0, 0)];
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(picker.classify(&path(&["w", "hpick_0", "hpick_icon_0"])), Some(PickerClick::Habbicon(7)));
        assert_eq!(picker.classify(&path(&["w", "hpick_1"])), None);
        assert_eq!(picker.classify(&path(&["w", "top_controls", "habbicon_open_hub_button"])), Some(PickerClick::OpenHub));
    }

    const SELECTOR_TEST: PickerStyle = PickerStyle {
        columns: 5,
        slot: 42,
        spacing: 2,
        min_height: 91,
        max_height: 292,
        top_bar: 42,
        bottom_padding: 6,
        filled: 0,
        empty: 0,
        hover: 0,
        blends: None,
        colored_fallback: true,
    };
}
