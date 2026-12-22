mod category;
mod clicks;
mod grid;
mod menus;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use proto::messages::StuffData;
use ui::layout::Node;
use ui::skin::{Rect, State};
use ui::window::{Caret, Window};

use super::pages::PAGES;
use crate::imaging::item_overlay::{Mark, Overlays, Shine};
pub use category::{Category, Menu};
pub(super) use clicks::has;
pub use clicks::{Click, classify};
pub use grid::{Phase, Thumb};

const CONTENT: &str = "contentArea";
const ALWAYS_SHOWN_TABS: [&str; 3] = ["furni", "pets", "badges"];
const HIDDEN_TABS: [&str; 3] = ["furni_by_room", "collectibles", "rentables"];
pub const TOKEN_PREFIX: &str = "token_";
const CATEGORIES: [&str; 6] = ["furni", "furni_by_room", "collectibles", "pets", "bots", "badges"];
pub const NEXT_ITEM: &str = "nextItemButton";
pub const VIEW_ITEM: &str = "viewItemButton";
pub const PLACE_BUTTON: &str = "placeinroom_btn";
pub const GOTO_ROOM: &str = "goto_room_btn";
pub const USE_BUTTON: &str = "use_btn";
pub const EXTEND_RENT: &str = "extendrent_btn";
pub const BUY_RENTED: &str = "buyrenteditem_btn";

const HIDDEN: [&str; 11] = [
    GOTO_ROOM,
    "offertotrade_cnt",
    "offertotrade_btn",
    USE_BUTTON,
    EXTEND_RENT,
    BUY_RENTED,
    NEXT_ITEM,
    VIEW_ITEM,
    "rarity_item_overlay_widget",
    "unique_limited_item_overlay_widget",
    "items.shown",
];

const THUMB_HIDDEN: [&str; 8] = [
    "unique_item_background_bitmap",
    "chest_background_bitmap",
    "badge",
    "recyclable_container",
    "unique_item_overlay_container",
    "chest_overlay_container",
    "rarity_item_overlay_container",
    "rent_state",
];

pub const THUMB_NORMAL: u32 = 0xCCCCCC;
pub const THUMB_UNSEEN: u32 = 0x9CCB65;
pub const PREVIEW_SLOT: &str = "furni_preview";
const FILTER_INPUT: &str = "filter";
const CLEAR_FILTER: &str = "clear_filter_button";
pub const PET_PREFIX: &str = "pet_";
pub const BOT_PREFIX: &str = "bot_";
const THUMB_PREFIX: &str = "thumb_";

pub fn thumb_name(index: usize) -> String {
    format!("{THUMB_PREFIX}{index}")
}

pub fn icon_slot(index: usize) -> String {
    format!("icon_{index}")
}

pub struct InventoryView {
    pub window: Window,
    pub(super) thumb: Node,
    page: Node,
    chest: Node,
    overlays: Arc<Overlays>,
    shine: Shine,
    subject: Option<PreviewSubject>,
    row: menus::MenuRow,
}

impl InventoryView {
    pub fn new(root: Node, mut thumb: Node, page: Node, chest: Node, overlays: Arc<Overlays>, bots: bool) -> Self {
        for name in THUMB_HIDDEN {
            if let Some(n) = thumb.find_mut(name) {
                n.visible = false;
            }
        }
        let mut window = Window::new(root);
        for name in HIDDEN_TABS.iter().chain(HIDDEN.iter()) {
            window.show(name, false);
        }
        if let Some(node) = window.node_mut("furni_preview_widget") {
            node.kind = "bitmap".into();
            node.name = PREVIEW_SLOT.into();
            node.clipping = true;
        }
        for name in ALWAYS_SHOWN_TABS {
            window.show(name, true);
        }
        window.show(Category::Bots.name(), bots);
        let row_height = page.rect.h;
        let mut view = Self { window, thumb, page, chest, overlays, shine: Shine::default(), subject: None, row: menus::MenuRow::default() };
        for category in [Category::Furni, Category::Collectibles, Category::Badges] {
            if let Some(list) = view.pages_mut(category) {
                list.visible = false;
                list.rect.y -= row_height - list.rect.h;
                list.resize(list.rect.w, row_height);
            }
        }
        view.show_category(Category::Furni);
        view.prepare_badges();
        view.set_phase(Phase::Loading);
        view
    }

    pub fn amend(&mut self, category: Category, name: &str, change: impl FnOnce(&mut Node)) {
        self.window.amend(&[CONTENT, category.name(), name], change);
    }

    pub fn write(&mut self, category: Category, name: &str, text: &str, caret: Caret) {
        self.window.write(&[CONTENT, category.name(), name], text, caret);
    }

    pub fn tab_node_mut(&mut self, category: Category, name: &str) -> Option<&mut Node> {
        self.window.node_at_mut(&[CONTENT, category.name(), name])
    }

    pub fn tab_rect(&self, category: Category, name: &str) -> Option<Rect> {
        self.window.rect_at(&[CONTENT, category.name(), name])
    }

    pub fn show_in(&mut self, category: Category, name: &str, visible: bool) {
        self.window.show_at(&[CONTENT, category.name(), name], visible);
    }

    pub fn show_category(&mut self, category: Category) {
        for c in Category::ALL {
            self.window.select(c.name(), c == category);
        }
        if let Some(area) = self.window.node_mut(CONTENT) {
            for child in &mut area.children {
                child.visible = &*child.name == category.name() || !CATEGORIES.contains(&&*child.name);
            }
        }
        self.window.arrange();
    }

    pub fn set_phase(&mut self, phase: Phase) {
        self.window.show("loading_container", phase == Phase::Loading);
        self.window.show("empty_container", phase == Phase::Empty);
        self.window.arrange();
    }

    pub fn set_content(&mut self, category: Category, names: &[&str], shown: bool) {
        for name in names {
            self.show_in(category, name, shown);
        }
    }

    pub fn menu(&self, menu: Menu) -> Option<&Node> {
        self.window.node_at(&menu.path())
    }

    pub fn menu_rect(&self, menu: Menu) -> Option<Rect> {
        self.window.rect_at(&menu.path())
    }

    pub fn menu_enabled(&self, menu: Menu) -> bool {
        self.menu(menu).is_some_and(|m| m.state != State::Disabled)
    }

    pub fn populate(&mut self, menu: Menu, items: Vec<String>, selection: usize) {
        if let Some(node) = self.window.node_at_mut(&menu.path()) {
            ui::dropmenu::populate(node, items);
            ui::dropmenu::select(node, selection);
        }
    }

    pub fn select(&mut self, menu: Menu, selection: usize) -> bool {
        self.window.node_at_mut(&menu.path()).is_some_and(|n| ui::dropmenu::select(n, selection))
    }

    pub fn enable_menu(&mut self, menu: Menu, enabled: bool) {
        if let Some(node) = self.window.node_at_mut(&menu.path()) {
            node.state = if enabled { State::Default } else { State::Disabled };
        }
    }

    pub fn set_filter_text(&mut self, category: Category, text: &str, focused: bool) {
        self.write(category, FILTER_INPUT, text, Caret::when(focused));
        self.show_in(category, CLEAR_FILTER, !text.is_empty());
    }

    pub fn shrink(&mut self) {
        let root = &mut *self.window.root;
        root.resize(root.rect.w, root.height_limits.0.max(1));
        self.window.arrange();
    }

    pub fn animate(&mut self, now_ms: f64) {
        self.shine.animate(now_ms, Some(&mut self.window.root));
    }

    pub fn mark_preview(&mut self, data: &StuffData) {
        let overlays = self.overlays.clone();
        for (name, mark) in
            [("unique_limited_item_overlay_widget", Mark::limited(data)), ("rarity_item_overlay_widget", Mark::rarity(data))]
        {
            if let Some(widget) = self.tab_node_mut(Category::Furni, name) {
                overlays.mark(widget, mark);
            }
        }
    }

    fn pages_mut(&mut self, category: Category) -> Option<&mut Node> {
        self.window.node_at_mut(&[CONTENT, category.name()])?.find_mut(PAGES)
    }

    pub fn set_preview(&mut self, name: &str, description: &str, subject: PreviewSubject) {
        let shown = |node: &str, text: &str| self.window.root.find(node).is_some_and(|node| node.caption == text);
        if self.subject == Some(subject) && shown("furni_name", name) && shown("furni_description", description) {
            return;
        }
        self.subject = Some(subject);
        for (button, shown) in [(NEXT_ITEM, subject.has_more()), (VIEW_ITEM, subject != PreviewSubject::Furni)] {
            if let Some(node) = self.tab_node_mut(Category::Furni, button) {
                node.visible = shown;
            }
        }
        self.window.caption("furni_name", name);
        self.window.caption("furni_description", description);
        self.window.arrange();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSubject {
    Furni,
    Photo,
    Present,
    Presents,
}

impl PreviewSubject {
    fn has_more(self) -> bool {
        matches!(self, Self::Photo | Self::Presents)
    }
}
