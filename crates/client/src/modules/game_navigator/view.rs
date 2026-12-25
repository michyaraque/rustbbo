use proto::messages::{ResultBlock, SearchResults};
use ui::layout::Node;
use ui::param::H_STRETCH;
use ui::window::{Caret, Window};

use super::results::{Rendering, ResultTemplates, is_open};
use super::thumbnails::Tiles;

const RIGHT_PANE_EXPANDED_X: i32 = 159;
const RIGHT_PANE_COLLAPSED_X: i32 = 7;
const LEFT_PANE_MARGIN: i32 = 6;
const LEFT_PANE_HIDE_MARGIN: i32 = 7;
const TAB_START: i32 = 115;
const TAB_PADDING: i32 = 20;
const LIST_INSET: i32 = 13;
const PLACEHOLDER_COLOR: &str = "0x9f9f9f";
const TEXT_COLOR: &str = "0x000000";
const FILTERS: [&str; 5] = ["", "roomname:", "owner:", "tag:", "group:"];

pub struct Templates {
    quick_link: Node,
    tab: Node,
}

pub struct NavigatorView {
    pub window: Window,
    templates: Templates,
    results: ResultTemplates,
    pub tiles: Tiles,
    opened: Vec<bool>,
    pub tabs: Vec<String>,
    pub filter_index: usize,
    links: usize,
    hovered_link: Option<usize>,
}

pub enum Click {
    Close,
    Tab(usize),
    Room(i32),
    Info(i32),
    Collapse(usize),
    Expand(usize),
    Toggle(usize),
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
    ToggleView(usize),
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
    if path.iter().any(|p| p == "category_name_region") {
        return Some(Click::Toggle(block?));
    }
    Some(match last {
        "header_button_close" => Click::Close,
        "go_to_room_region" => Click::Room(index_in(path, "room_")? as i32),
        "info_popup_click_region" => Click::Info(index_in(path, "room_")? as i32),
        "category_collapse" => Click::Collapse(block?),
        "category_expand" => Click::Expand(block?),
        "category_show_more" => Click::ShowMore(block?),
        "category_add_quick_link" => Click::AddQuickLink(block?),
        "category_toggle_tiles" | "category_toggle_rows" => Click::ToggleView(block?),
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
        let mut tile_container = category.take("navigator_entry_tile_container")?;
        let tile = tile_container.take("navigator_entry_tile")?;
        tile_container.children.clear();
        if let Some(content) = category.find_mut("category_content") {
            content.children.clear();
        }
        let list_width = root.find("block_results").map_or(407, |b| b.rect.w) - LIST_INSET;
        let mut view = Self {
            window: Window::new(root),
            templates: Templates { quick_link, tab },
            results: ResultTemplates { category, collapsed, row, tile_container, tile, no_results, width: list_width },
            tiles: Tiles::default(),
            opened: Vec::new(),
            tabs: Vec::new(),
            filter_index: 0,
            links: 0,
            hovered_link: None,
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
        self.window.root.width_limits = (width, width);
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
        self.links = links.len();
        self.hovered_link = None;
        if let Some(list) = self.window.root.find_mut("quicklinks_list") {
            match list.find_tag_mut("_ITEMLIST") {
                Some(items) => items.children = links,
                None => list.children = links,
            }
        }
        self.window.arrange();
    }

    pub fn hover_quick_links(&mut self, path: Option<&[String]>) {
        let hovered = path.and_then(|p| index_in(p, "link_")).filter(|&i| i < self.links);
        if hovered == self.hovered_link {
            return;
        }
        for (index, visible) in [(self.hovered_link, false), (hovered, true)] {
            if let Some(button) = index.and_then(|i| self.window.node_at_mut(&[&format!("link_{i}"), "remove_quick_link"])) {
                button.visible = visible;
            }
        }
        self.hovered_link = hovered;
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
        let vacant = text.is_empty() && !focused;
        self.window.set_var(&["search_input"], "text_color", if vacant { PLACEHOLDER_COLOR } else { TEXT_COLOR });
        if vacant {
            self.window.amend(&["search_input"], |input| {
                input.vars.get("placeholder").map_or("", |text| text).clone_into(&mut input.caption);
                input.write_var("caret", "false");
            });
        } else {
            self.window.write(&["search_input"], text, Caret::when(focused));
        }
        self.window.show("refreshButtonContainer", !text.is_empty());
    }

    pub fn set_placeholder(&mut self, placeholder: String) {
        if let Some(input) = self.window.node_mut("search_input") {
            input.vars.insert("placeholder".into(), placeholder.into());
        }
    }

    pub fn show_results(
        &mut self,
        results: &SearchResults,
        collapsed: &[String],
        rendering: &Rendering,
        title: impl Fn(&ResultBlock) -> String,
    ) {
        self.tiles.clear();
        self.opened.clear();
        self.opened.extend(results.blocks.iter().map(|block| is_open(results, block, collapsed)));
        let blocks: Vec<Node> = if results.blocks.is_empty() {
            vec![self.results.no_results.clone()]
        } else {
            results
                .blocks
                .iter()
                .zip(&self.opened)
                .enumerate()
                .map(|(i, (b, &open))| self.results.block(i, b, open, title(b), rendering, &mut self.tiles))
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

    pub fn replace_block(&mut self, index: usize, block: &ResultBlock, open: bool, rendering: &Rendering, title: String) {
        self.tiles.clear_block(index);
        let node = self.results.block(index, block, open, title, rendering, &mut self.tiles);
        let Some(list) = self.window.root.find_mut("block_results").and_then(|r| r.find_tag_mut("_ITEMLIST")) else { return };
        if let Some(slot) = list.children.get_mut(index) {
            *slot = node;
        }
        if let Some(opened) = self.opened.get_mut(index) {
            *opened = open;
        }
        self.window.arrange();
    }

    pub fn is_block_open(&self, index: usize) -> bool {
        self.opened.get(index).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{BlockAction, ViewMode};

    use super::*;
    use crate::imaging::room_thumbnail::ThumbnailSource;

    #[test]
    fn filters_and_clicks_follow_the_reference() {
        assert_eq!(NavigatorView::parse_filter("owner:bob"), (2, "bob"));
        assert_eq!(NavigatorView::parse_filter("lobby"), (0, "lobby"));
        let path: Vec<String> = ["root", "block_results", "block_2", "room_7", "go_to_room_region"].iter().map(|s| s.to_string()).collect();
        assert!(matches!(classify(&path), Some(Click::Room(7))));
    }

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    fn view() -> NavigatorView {
        let tiles = named("navigator_entry_tile_container", vec![named("navigator_entry_tile", Vec::new())]);
        let category = named("category_container", vec![named("navigator_entry_row_container", Vec::new()), tiles]);
        let list = Node { tags: vec!["_ITEMLIST".into()], ..Node::default() };
        let parts = vec![
            category,
            named("category_container_collapsed", Vec::new()),
            named("no_results_container", Vec::new()),
            named("top_view_select_tab_button", Vec::new()),
            named("quick_link", Vec::new()),
            named("block_results", vec![list]),
        ];
        NavigatorView::new(named("root", parts)).expect("every template is there")
    }

    #[test]
    fn a_category_the_hotel_sends_closed_opens_and_closes_again() {
        let block = |code: &str, force_closed| ResultBlock {
            code: code.into(),
            text: String::new(),
            action: BlockAction::None,
            force_closed,
            view: ViewMode::Tiles,
            rooms: Vec::new(),
        };
        let results = SearchResults { code: "official_view".into(), filter: String::new(), blocks: vec![block("lobbies", false), block("games", true)] };
        let source = ThumbnailSource::default();
        let rendering = Rendering { search_code: "official_view", thumbnails_allowed: true, source: &source };
        let mut view = view();
        view.show_results(&results, &[], &rendering, |block| block.code.clone());
        assert_eq!([0, 1].map(|index| view.is_block_open(index)), [true, false]);
        for open in [true, false] {
            view.replace_block(1, &results.blocks[1], open, &rendering, String::new());
            assert_eq!(view.is_block_open(1), open);
        }
    }
}
