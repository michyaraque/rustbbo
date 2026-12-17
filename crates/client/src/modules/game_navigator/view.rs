use proto::messages::{BlockAction, DoorMode, GuestRoom, ResultBlock, SearchResults};
use ui::layout::Node;
use ui::param::H_STRETCH;
use ui::window::Window;

const RIGHT_PANE_EXPANDED_X: i32 = 159;
const RIGHT_PANE_COLLAPSED_X: i32 = 7;
const LEFT_PANE_MARGIN: i32 = 6;
const LEFT_PANE_HIDE_MARGIN: i32 = 7;
const TAB_START: i32 = 115;
const TAB_PADDING: i32 = 20;
const ROW_HEIGHT: i32 = 20;
const CATEGORY_CHROME: i32 = 16;
const BACKGROUND_CHROME: i32 = 12;
const LIST_INSET: i32 = 13;
const PLACEHOLDER_COLOR: &str = "0x9f9f9f";
const TEXT_COLOR: &str = "0x000000";
const FILTERS: [&str; 5] = ["", "roomname:", "owner:", "tag:", "group:"];
const ODD_ROW_TINT: u32 = 0x8F9FFF;
const DEFAULT_FILL: u32 = 0xFFFFFF;

pub struct Templates {
    quick_link: Node,
    category: Node,
    collapsed: Node,
    row: Node,
    no_results: Node,
    tab: Node,
}

pub struct NavigatorView {
    pub window: Window,
    templates: Templates,
    pub tabs: Vec<String>,
    pub filter_index: usize,
    list_width: i32,
}

pub enum Click {
    Close,
    Tab(usize),
    Room(i32),
    Info(i32),
    Collapse(usize),
    Expand(usize),
    ShowMore(usize),
    Back,
    SearchField,
    ClearSearch,
    Refresh,
    Filter,
    TogglePane,
    QuickLink(usize),
    RemoveQuickLink(usize),
    AddQuickLink(usize),
    CreateRoom,
    RandomRoom,
    PromoteRoom,
}

fn index_in(path: &[String], prefix: &str) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Click> {
    let last = path.last()?.as_str();
    for (region, click) in [("create_room", Click::CreateRoom), ("random_room", Click::RandomRoom), ("promote_room", Click::PromoteRoom)] {
        if path.iter().any(|p| p == region) {
            return Some(click);
        }
    }
    let block = index_in(path, "block_");
    Some(match last {
        "header_button_close" => Click::Close,
        "go_to_room_region" => Click::Room(index_in(path, "room_")? as i32),
        "info_popup_click_region" => Click::Info(index_in(path, "room_")? as i32),
        "category_collapse" | "category_name_region" if path.iter().any(|p| p.starts_with("block_")) => {
            if path.iter().any(|p| p == "category_expand") { Click::Expand(block?) } else { Click::Collapse(block?) }
        }
        "category_expand" => Click::Expand(block?),
        "category_show_more" => Click::ShowMore(block?),
        "category_add_quick_link" => Click::AddQuickLink(block?),
        "temp_back" => Click::TogglePane,
        "remove_quick_link" => Click::RemoveQuickLink(index_in(path, "link_")?),
        "category_back" => Click::Back,
        "search_input" => Click::SearchField,
        "clear_search_button" => Click::ClearSearch,
        "refreshButton" => Click::Refresh,
        "_DROPLIST_REGION" | "filter_type_drop_menu" => Click::Filter,
        _ => match index_in(path, "link_") {
            Some(i) => Click::QuickLink(i),
            None => Click::Tab(index_in(path, "tab_")?),
        },
    })
}

fn usercount_color(users: i32, max: i32) -> u32 {
    let pct = if max > 0 { 100 * users / max } else { 0 };
    match (pct, users) {
        (92.., _) => 0xC2332C,
        (50.., _) => 0xFFB11B,
        (_, 1..) => 0x63B162,
        _ => 0xCBCAC1,
    }
}

fn modulated_background(tint: u32, base: u32) -> u32 {
    let channel = |shift: u32| {
        let b = ((base >> shift) & 0xFF) as f64 / 255.0;
        let t = ((tint >> shift) & 0xFF) as f64 / 255.0;
        b * (t * 1.5).min(1.0) * 255.0
    };
    ((channel(16) as u32) << 16) + ((channel(8) as u32) << 8) + channel(0) as u32
}

fn door_icon(door: DoorMode) -> &'static str {
    match door {
        DoorMode::Doorbell => "newnavigator_doormode_doorbell_small",
        DoorMode::Password => "newnavigator_doormode_password_small",
        DoorMode::Invisible => "newnavigator_doormode_invisible_small",
        _ => "",
    }
}

impl NavigatorView {
    pub fn new(mut root: Node) -> Option<Self> {
        let mut take = |name: &str| root.take(name);
        let (category, collapsed, no_results) =
            (take("category_container")?, take("category_container_collapsed")?, take("no_results_container")?);
        let tab = take("top_view_select_tab_button")?;
        let mut quick_link = take("quick_link")?;
        if let Some(text) = quick_link.find_mut("quick_link_text") {
            text.caption.clear();
        }
        let mut category = category;
        let row = category.take("navigator_entry_row_container")?;
        category.take("navigator_entry_tile_container");
        let list_width = root.find("block_results").map_or(407, |b| b.rect.w) - LIST_INSET;
        let mut view = Self {
            window: Window::new(root),
            templates: Templates { quick_link, category, collapsed, row, no_results, tab },
            tabs: Vec::new(),
            filter_index: 0,
            list_width,
        };
        view.window.show("_DROPLIST_ITEMLIST", false);
        view.set_left_pane(false);
        view.set_filter(0, "");
        Some(view)
    }

    pub fn set_left_pane(&mut self, visible: bool) {
        if self.window.root.find("left_pane").is_some_and(|p| p.visible == visible) {
            return;
        }
        let shift = RIGHT_PANE_EXPANDED_X - LEFT_PANE_MARGIN + LEFT_PANE_HIDE_MARGIN;
        let pane_x = if visible { RIGHT_PANE_EXPANDED_X } else { RIGHT_PANE_COLLAPSED_X };
        if let Some(pane) = self.window.node_mut("right_pane") {
            pane.params &= !H_STRETCH;
            pane.rect.x = pane_x;
        }
        let delta = if visible { shift - RIGHT_PANE_COLLAPSED_X } else { RIGHT_PANE_COLLAPSED_X - shift };
        let (width, height) = (self.window.root.rect.w + delta, self.window.root.rect.h);
        self.window.root.resize(width, height);
        if let Some(pane) = self.window.node_mut("right_pane") {
            pane.params |= H_STRETCH;
        }
        self.window.show("left_pane", visible);
        self.window.show("left_hide_container", visible);
        self.window.show("left_show_container", !visible);
        if let Some(tabs) = self.window.node_mut("top_view_select_tab_context") {
            tabs.rect.x = if visible { TAB_START } else { TAB_START - shift / 2 };
        }
        self.window.arrange();
    }

    pub fn left_pane_visible(&self) -> bool {
        self.window.root.find("left_pane").is_some_and(|p| p.visible)
    }

    pub fn set_quick_links(&mut self, captions: &[String]) {
        let links: Vec<Node> = captions
            .iter()
            .enumerate()
            .map(|(i, caption)| {
                let mut link = self.templates.quick_link.clone();
                link.name = format!("link_{i}").into();
                if let Some(text) = link.find_mut("quick_link_text") {
                    text.caption = caption.clone();
                }
                link
            })
            .collect();
        if let Some(list) = self.window.root.find_mut("quicklinks_list") {
            match list.find_tag_mut("_ITEMLIST") {
                Some(items) => items.children = links,
                None => list.children = links,
            }
        }
        self.window.arrange();
    }

    pub fn tab_widths(&self, captions: &[String], mut measure: impl FnMut(&Node) -> i32) -> Vec<i32> {
        let mut title = self.templates.tab.find("title").cloned().unwrap_or_default();
        captions
            .iter()
            .map(|c| {
                title.caption.clone_from(c);
                measure(&title)
            })
            .collect()
    }

    pub fn set_tabs(&mut self, codes: Vec<String>, caption: impl Fn(&str) -> String, width: impl Fn(&str) -> i32) {
        let tabs: Vec<Node> = codes
            .iter()
            .enumerate()
            .map(|(i, code)| {
                let mut tab = self.templates.tab.clone();
                tab.name = format!("tab_{i}").into();
                let text = caption(code);
                let height = tab.rect.h;
                tab.resize(width(&text) + TAB_PADDING, height);
                if let Some(title) = tab.find_mut("title") {
                    title.caption = text;
                }
                tab
            })
            .collect();
        if let Some(selector) = self.window.root.find_tag_mut("_SELECTOR") {
            selector.children = tabs;
        }
        self.tabs = codes;
        self.window.arrange();
    }

    pub fn select_tab(&mut self, code: &str) {
        for i in 0..self.tabs.len() {
            let selected = self.tabs[i] == code;
            self.window.select(&format!("tab_{i}"), selected);
        }
    }

    pub fn set_filter(&mut self, index: usize, text: &str) {
        self.filter_index = index.min(FILTERS.len() - 1);
        let caption =
            self.window.root.find("filter_type_drop_menu").and_then(|d| d.items.get(self.filter_index)).cloned().unwrap_or_default();
        self.window.caption("_DROPLIST_TITLETEXT", caption);
        self.set_search_text(text, false);
    }

    pub fn filter_prefix(&self) -> &'static str {
        FILTERS[self.filter_index]
    }

    pub fn parse_filter(filter: &str) -> (usize, &str) {
        for (prefix, index) in [("owner:", 2), ("roomname:", 1), ("tag:", 3), ("group:", 4)] {
            if let Some(rest) = filter.strip_prefix(prefix) {
                return (index, rest);
            }
        }
        (0, filter)
    }

    pub fn set_search_text(&mut self, text: &str, focused: bool) {
        let placeholder = text.is_empty() && !focused;
        if let Some(input) = self.window.node_mut("search_input") {
            input.caption = if placeholder { input.var("placeholder").unwrap_or_default().to_string() } else { text.to_string() };
            input.vars.insert("text_color".into(), if placeholder { PLACEHOLDER_COLOR } else { TEXT_COLOR }.into());
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
        self.window.show("refreshButtonContainer", !text.is_empty());
    }

    pub fn set_placeholder(&mut self, placeholder: String) {
        if let Some(input) = self.window.node_mut("search_input") {
            input.vars.insert("placeholder".into(), placeholder.into());
        }
    }

    fn row(&self, room: &GuestRoom, index: usize) -> Node {
        let mut row = self.templates.row.clone();
        row.name = format!("room_{}", room.id).into();
        if index.is_multiple_of(2) {
            row.color = Some(modulated_background(ODD_ROW_TINT, row.color.unwrap_or(DEFAULT_FILL)));
        }
        if let Some(n) = row.find_mut("room_name") {
            n.caption = room.name.clone();
        }
        if let Some(n) = row.find_mut("room_usercount") {
            n.caption = room.users.to_string();
        }
        if let Some(n) = row.find_mut("room_info_usercount_border") {
            n.color = Some(usercount_color(room.users, room.max_users));
        }
        if let Some(n) = row.find_mut("doormode_icon") {
            let icon = door_icon(room.door);
            n.visible = !icon.is_empty();
            n.vars.insert("asset_uri".into(), icon.into());
        }
        if let Some(n) = row.find_mut("grouphome_icon") {
            n.visible = room.group.as_ref().is_some_and(|g| !g.badge.is_empty());
        }
        row
    }

    fn block(&self, index: usize, block: &ResultBlock, open: bool, title: String) -> Node {
        let mut node = if open { self.templates.category.clone() } else { self.templates.collapsed.clone() };
        node.name = format!("block_{index}").into();
        if let Some(n) = node.find_mut("category_name") {
            n.caption = title;
        }
        for (name, visible) in [
            ("category_back", block.action == BlockAction::Back),
            ("category_collapse", block.action != BlockAction::Back),
            ("category_show_more", block.action == BlockAction::ShowMore),
            ("category_add_quick_link", !block.code.contains("official_view")),
            ("category_toggle_tiles", false),
            ("category_toggle_rows", false),
        ] {
            if let Some(n) = node.find_mut(name) {
                n.visible = visible;
            }
        }
        if !open {
            return node;
        }
        let rows: Vec<Node> = block.rooms.iter().enumerate().map(|(i, r)| self.row(r, i)).collect();
        let slots = rows.len() as i32 + 1;
        if let Some(content) = node.find_mut("category_content") {
            content.children = rows;
            content.vars.insert("spacing".into(), "0".into());
        }
        let width = self.list_width;
        node.resize(width, CATEGORY_CHROME + ROW_HEIGHT * slots);
        if let Some(background) = node.find_mut("category_content_background") {
            let w = background.rect.w;
            background.resize(w, BACKGROUND_CHROME + ROW_HEIGHT * slots);
        }
        node
    }

    pub fn show_results(&mut self, results: &SearchResults, collapsed: &[String], title: impl Fn(&ResultBlock) -> String) {
        let blocks: Vec<Node> = if results.blocks.is_empty() {
            vec![self.templates.no_results.clone()]
        } else {
            let single = results.blocks.len() == 1;
            results
                .blocks
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let open = (!collapsed.contains(&b.code) || single) && !b.force_closed;
                    self.block(i, b, open, title(b))
                })
                .collect()
        };
        if let Some(list) = self.window.root.find_mut("block_results").and_then(|r| r.find_tag_mut("_ITEMLIST")) {
            list.children = blocks;
            list.scroll = 0;
        }
        let event_mode = matches!(results.code.as_str(), "roomads_view" | "myworld_view");
        self.window.show("promote_room_border", event_mode);
        self.window.show("random_room_border", !event_mode);
        self.select_tab(&results.code);
        let (index, text) = Self::parse_filter(&results.filter);
        self.filter_index = index;
        self.set_filter(index, text);
        self.window.arrange();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_usercount_colors_follow_the_reference() {
        assert_eq!(NavigatorView::parse_filter("owner:bob"), (2, "bob"));
        assert_eq!(NavigatorView::parse_filter("lobby"), (0, "lobby"));
        assert_eq!(usercount_color(24, 25), 0xC2332C);
        assert_eq!(usercount_color(13, 25), 0xFFB11B);
        assert_eq!(usercount_color(1, 25), 0x63B162);
        assert_eq!(usercount_color(0, 25), 0xCBCAC1);
        assert_eq!(modulated_background(ODD_ROW_TINT, DEFAULT_FILL), 0xD6EEFF);
        let path: Vec<String> = ["root", "block_results", "block_2", "room_7", "go_to_room_region"].iter().map(|s| s.to_string()).collect();
        assert!(matches!(classify(&path), Some(Click::Room(7))));
    }
}
