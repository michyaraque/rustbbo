use ui::layout::Node;
use ui::window::Window;

const SHOWN_TABS: [&str; 3] = ["furni", "pets", "badges"];
const HIDDEN_TABS: [&str; 4] = ["furni_by_room", "collectibles", "rentables", "bots"];
const CATEGORIES: [&str; 6] = ["furni", "furni_by_room", "collectibles", "pets", "bots", "badges"];
const HIDDEN: [&str; 15] = [
    "furni_extra",
    "goto_room_btn",
    "offertotrade_cnt",
    "offertotrade_btn",
    "sell_btn",
    "use_btn",
    "extendrent_btn",
    "buyrenteditem_btn",
    "icons_element_list",
    "nextItemButton",
    "viewItemButton",
    "rarity_item_overlay_widget",
    "unique_limited_item_overlay_widget",
    "item_grid_pages",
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
const THUMB_COLOR: u32 = 0xCCCCCC;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Empty,
    Content,
}

pub struct Thumb {
    pub count: i32,
    pub selected: bool,
}

pub enum Click {
    Close,
    Place,
    Select(usize),
}

pub fn classify(path: &[String]) -> Option<Click> {
    if path.iter().any(|p| p == "header_button_close") {
        return Some(Click::Close);
    }
    if path.iter().any(|p| p == "placeinroom_btn") {
        return Some(Click::Place);
    }
    path.iter().find_map(|p| p.strip_prefix("thumb_").and_then(|i| i.parse().ok())).map(Click::Select)
}

pub fn icon_slot(index: usize) -> String {
    format!("icon_{index}")
}

pub struct InventoryView {
    pub window: Window,
    thumb: Node,
}

impl InventoryView {
    pub fn new(root: Node, mut thumb: Node) -> Self {
        for name in THUMB_HIDDEN {
            if let Some(n) = thumb.find_mut(name) {
                n.visible = false;
            }
        }
        let mut window = Window::new(root);
        for name in HIDDEN_TABS.iter().chain(HIDDEN.iter()) {
            window.show(name, false);
        }
        for name in SHOWN_TABS {
            window.show(name, true);
        }
        window.select("furni", true);
        if let Some(area) = window.node_mut("contentArea") {
            for child in &mut area.children {
                child.visible = &*child.name == "furni" || !CATEGORIES.contains(&&*child.name);
            }
        }
        let mut view = Self { window, thumb };
        view.set_phase(Phase::Loading);
        view
    }

    pub fn set_phase(&mut self, phase: Phase) {
        let content = phase == Phase::Content;
        self.window.show("loading_container", phase == Phase::Loading);
        self.window.show("empty_container", phase == Phase::Empty);
        for name in ["grid_container", "preview_container", "options_container"] {
            self.window.show(name, content);
        }
        self.window.arrange();
    }

    pub fn set_thumbs(&mut self, thumbs: &[Thumb]) {
        let nodes: Vec<Node> = thumbs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut node = self.thumb.clone();
                node.name = format!("thumb_{i}").into();
                if let Some(border) = node.children.iter_mut().find(|c| &*c.kind == "border") {
                    border.color = Some(THUMB_COLOR);
                }
                if let Some(bitmap) = node.find_mut("bitmap") {
                    bitmap.name = icon_slot(i).into();
                }
                if let Some(n) = node.find_mut("number_container") {
                    n.visible = t.count >= 2;
                }
                if let Some(n) = node.find_mut("number") {
                    n.caption = t.count.to_string();
                }
                if let Some(n) = node.find_mut("outline") {
                    n.visible = t.selected;
                }
                node
            })
            .collect();
        if let Some(grid) = self.window.root.find_mut("item_grid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = nodes;
        }
        self.window.arrange();
    }

    pub fn set_preview(&mut self, name: String, description: String) {
        self.window.caption("furni_name", name);
        self.window.caption("furni_description", description);
        self.window.arrange();
    }
}
