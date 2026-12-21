use proto::messages::WiredContextMenuItem;
use crate::engine::text::TextCache;
use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use crate::content::UiContent;

const TEMPLATE: &str = "item_template";
const TITLE: &str = "title";
const BORDER: &str = "border";
const ITEMS: &str = "items";
const SEPARATOR: &str = "title_separator";
const BUTTON: &str = "button";
const LABEL: &str = "label";
const ITEMLIST: &str = "_ITEMLIST";
const SCROLLBAR: &str = "_SCROLLBAR";
const ROW: &str = "wired_menu_row_";
const NORMAL: i32 = 0;
const MIN_WIDTH: i32 = 107;
const MAX_WIDTH: i32 = 198;
const MAX_LIST_HEIGHT: i32 = 360;
const MIN_ITEMS_Y: i32 = 28;
const TITLE_GAP: i32 = 5;
const BOTTOM: i32 = 22;
const TITLE_PADDING: i32 = 4;
const LABEL_PADDING: i32 = 14;
const LABEL_X: i32 = 8;
const LABEL_INSET: i32 = 10;
const BUTTON_OVERHANG: i32 = 6;
const BUTTON_EXTRA_HEIGHT: i32 = 9;
const MIN_ROW_HEIGHT: i32 = 26;
const TEXT_GUTTER: i32 = 4;
const BUTTON_COLOR: u32 = 0xff2f414e;
const BUTTON_HOVER_COLOR: u32 = 0xff48a4cd;
const LABEL_COLOR: &str = "0xffffff";
const LABEL_DISABLED_COLOR: &str = "0x8ba0b0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Normal,
    Option(i32),
}

#[derive(Debug, Clone, Copy)]
struct Row {
    id: i32,
    enabled: bool,
    natural_width: i32,
}

pub struct WiredMenu {
    pub window: Window,
    template: Node,
    rows: Vec<Row>,
    hovered: Option<usize>,
}

fn row_name(index: usize) -> String {
    format!("{ROW}{index}")
}

fn take(node: &mut Node, name: &str) -> Option<Node> {
    if let Some(i) = node.children.iter().position(|c| &*c.name == name) {
        return Some(node.children.remove(i));
    }
    node.children.iter_mut().find_map(|c| take(c, name))
}

fn wrapped_height(ui: &UiContent, cache: &mut TextCache, node: &Node) -> i32 {
    crate::windows::text_height(ui, cache, node) + TEXT_GUTTER
}

fn resize_row(ui: &UiContent, cache: &mut TextCache, row: &mut Node, width: i32) -> i32 {
    let height = row.rect.h;
    row.resize(width, height);
    let mut label_height = 0;
    if let Some(label) = row.find_mut(LABEL) {
        label.rect.w = width - LABEL_INSET;
        label.rect.x = LABEL_X;
        label.rect.h = wrapped_height(ui, cache, label);
        label_height = label.rect.h;
    }
    let height = MIN_ROW_HEIGHT.max(label_height + LABEL_INSET) + 1;
    let current = row.rect.w;
    row.resize(current, height);
    if let Some(button) = row.find_mut(BUTTON) {
        button.rect.w = width + BUTTON_OVERHANG;
        button.rect.h = height + BUTTON_EXTRA_HEIGHT;
    }
    height
}

impl WiredMenu {
    pub fn new(ui: &UiContent) -> Self {
        let mut root = ui.wired_context_menu.root.clone();
        let template = take(&mut root, TEMPLATE).unwrap_or_default();
        Self { window: Window::new(root).in_context(Context::Widgets), template, rows: Vec::new(), hovered: None }
    }

    fn list(&mut self) -> Option<&mut Node> {
        self.window.node_mut(ITEMS).and_then(|n| n.find_tag_mut(ITEMLIST))
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.hovered = None;
        if let Some(list) = self.list() {
            list.children.clear();
            list.scroll = 0;
        }
    }

    fn add_row(&mut self, ui: &UiContent, cache: &mut TextCache, id: i32, name: &str, enabled: bool) {
        let mut row = self.template.clone();
        row.name = row_name(self.rows.len()).into();
        row.visible = true;
        let mut natural_width = 0;
        if let Some(label) = row.find_mut(LABEL) {
            label.caption = name.to_string();
            natural_width = crate::windows::text_width(ui, cache, label) + LABEL_PADDING;
            label.vars.insert("text_color".into(), if enabled { LABEL_COLOR } else { LABEL_DISABLED_COLOR }.into());
        }
        if let Some(button) = row.find_mut(BUTTON) {
            button.color = Some(BUTTON_COLOR);
            button.state = if enabled { State::Default } else { State::Disabled };
        }
        self.rows.push(Row { id, enabled, natural_width });
        if let Some(list) = self.list() {
            list.children.push(row);
        }
    }

    fn content_height(&mut self, ui: &UiContent, cache: &mut TextCache, width: i32) -> i32 {
        let Some(list) = self.list() else { return 0 };
        let spacing = list.var("spacing").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let mut total = (list.children.len() as i32 - 1).max(0) * spacing;
        for row in &mut list.children {
            total += resize_row(ui, cache, row, width);
        }
        total
    }

    pub fn initialize(&mut self, ui: &UiContent, cache: &mut TextCache, title: &str, items: &[WiredContextMenuItem], normal: Option<&str>) {
        self.clear();
        let title_width = match self.window.node_mut(TITLE) {
            Some(node) => {
                node.caption = title.to_string();
                crate::windows::text_width(ui, cache, node) + TITLE_PADDING + node.rect.x * 2
            }
            None => 0,
        };
        for item in items {
            self.add_row(ui, cache, item.id, &item.name, item.enabled);
        }
        if let Some(caption) = normal {
            self.add_row(ui, cache, NORMAL, caption, true);
        }
        let widest = self.rows.iter().map(|r| r.natural_width).max().unwrap_or(0);
        let items_x = self.window.root.find(ITEMS).map_or(0, |n| n.rect.x);
        let width_for = |extra: i32| MIN_WIDTH.max(MAX_WIDTH.min(title_width.max(widest + items_x * 2 + extra)));
        let mut border_width = width_for(0);
        let mut list_width = border_width - items_x * 2;
        self.set_list_width(list_width);
        let content = self.content_height(ui, cache, list_width);
        let scrollbar = self.window.root.find(ITEMS).and_then(|n| n.find_tag(SCROLLBAR)).map_or(0, |s| s.rect.w);
        let scrolls = content > MAX_LIST_HEIGHT;
        if scrolls {
            border_width = width_for(scrollbar);
            list_width = border_width - items_x * 2;
            self.set_list_width(list_width);
        }
        let visible_width = if scrolls { list_width - scrollbar } else { list_width };
        let list_height = MAX_LIST_HEIGHT.min(self.content_height(ui, cache, visible_width));
        let root = self.window.root.rect;
        let border = self.window.root.find(BORDER).map_or(root, |b| b.rect);
        let chrome = (root.w - border.w, root.h - border.h);
        if let Some(border) = self.window.node_mut(BORDER) {
            let height = border.rect.h;
            border.resize(border_width, height);
        }
        let title_bottom = match self.window.node_mut(TITLE) {
            Some(node) => {
                node.rect.h = wrapped_height(ui, cache, node);
                node.rect.y + node.rect.h
            }
            None => 0,
        };
        let items_y = MIN_ITEMS_Y.max(title_bottom + TITLE_GAP);
        if let Some(items) = self.window.node_mut(ITEMS) {
            items.resize(list_width, list_height);
            items.rect.y = items_y;
        }
        if let Some(separator) = self.window.node_mut(SEPARATOR) {
            separator.rect.y = items_y - 1;
        }
        let border_height = items_y + list_height + BOTTOM;
        if let Some(border) = self.window.node_mut(BORDER) {
            border.resize(border_width, border_height);
        }
        self.window.root.resize_aligned(border_width + chrome.0, border_height + chrome.1);
        self.window.arrange();
        if scrolls {
            self.content_height(ui, cache, visible_width);
            self.window.arrange();
        }
    }

    fn set_list_width(&mut self, width: i32) {
        if let Some(items) = self.window.node_mut(ITEMS) {
            let height = items.rect.h;
            items.resize(width, height);
        }
    }

    pub fn clicked(&self, path: &[String]) -> Option<Pick> {
        if !path.iter().any(|p| p == BUTTON) {
            return None;
        }
        let index = path.iter().find_map(|p| p.strip_prefix(ROW)).and_then(|i| i.parse::<usize>().ok())?;
        let row = self.rows.get(index).filter(|r| r.enabled)?;
        Some(if row.id == NORMAL { Pick::Normal } else { Pick::Option(row.id) })
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let hovered = self
            .window
            .hit(x, y)
            .and_then(|path| path.iter().find_map(|p| p.strip_prefix(ROW)).and_then(|i| i.parse::<usize>().ok()))
            .filter(|i| self.rows.get(*i).is_some_and(|r| r.enabled));
        if hovered == self.hovered {
            return;
        }
        self.hovered = hovered;
        let Some(list) = self.list() else { return };
        for (i, row) in list.children.iter_mut().enumerate() {
            if let Some(button) = row.find_mut(BUTTON) {
                button.color = Some(if Some(i) == hovered { BUTTON_HOVER_COLOR } else { BUTTON_COLOR });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(rows: &[(i32, bool)]) -> WiredMenu {
        let rows = rows.iter().map(|&(id, enabled)| Row { id, enabled, natural_width: 0 }).collect();
        WiredMenu { window: Window::new(Node::default()), template: Node::default(), rows, hovered: None }
    }

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn rows_pick_their_option_and_the_normal_row() {
        let menu = menu(&[(4, true), (9, false), (NORMAL, true)]);
        assert_eq!(menu.clicked(&path(&["border", "items", "_ITEMLIST", "wired_menu_row_0", "button", "label"])), Some(Pick::Option(4)));
        assert_eq!(menu.clicked(&path(&["border", "items", "_ITEMLIST", "wired_menu_row_1", "button"])), None);
        assert_eq!(menu.clicked(&path(&["border", "items", "_ITEMLIST", "wired_menu_row_2", "button"])), Some(Pick::Normal));
        assert_eq!(menu.clicked(&path(&["border", "items", "_ITEMLIST", "wired_menu_row_0", "separator"])), None);
    }
}
