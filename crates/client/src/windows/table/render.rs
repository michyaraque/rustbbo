use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use super::cell::{Align, CellKind, Column, Cut};
use super::{HIGHLIGHT_MS, Table, TableRow, marks};

const ROW_HEIGHT: i32 = 20;
const SCROLLBAR_OFFSET: i32 = 21;
const LAZY_CHUNKING: f64 = 30.0;
const SCROLL_BUFFER: f64 = 2.0;
const COLOR_SELECTED_FOCUSED: u32 = 12116732;
const COLOR_SELECTED: u32 = 13750737;
const COLOR_EVEN_ROW: u32 = 15395562;
const COLOR_ODD_ROW: u32 = 16382457;
const HIGHLIGHT_FRAME_MS: f64 = 1000.0 / 60.0;
const HIGHLIGHT_TARGET: f64 = 0.35;
const OVERFLOW: &str = "...";
const TEXT_GUTTER: i32 = 4;

#[derive(Debug, Clone)]
pub(super) struct Templates {
    root: Node,
    title_row: Node,
    splitter: Node,
    title_cell: Node,
    row: Node,
    cell: Node,
    highlight: Node,
    text: Node,
    input: Node,
    link: Node,
    button: Option<Node>,
}

impl Templates {
    pub(super) fn new(template: &Node) -> Option<Self> {
        let mut root = template.clone();
        let mut title_row = root.take("table_titlerow")?;
        let splitter = root.take("splitter")?;
        let title_cell = (!title_row.children.is_empty()).then(|| title_row.children.remove(0))?;
        let items = root.find_mut("table_items")?.find_tag_mut("_ITEMLIST")?;
        let mut row = (items.children.len() > 1).then(|| items.children.remove(1))?;
        let mut cell = (!row.children.is_empty()).then(|| row.children.remove(0))?;
        let highlight = cell.take("highlight_border")?;
        let text = cell.take("element_text")?;
        let input = cell.take("element_input")?;
        let link = cell.take("link_container")?;
        let button = cell.take("extra_button");
        Some(Self { root, title_row, splitter, title_cell, row, cell, highlight, text, input, link, button })
    }
}

impl<R: TableRow> Table<R> {
    fn row_width(&self, contents_w: i32, items_h: i32) -> i32 {
        let scrollbar = self.rows.len() as i32 * ROW_HEIGHT > items_h;
        contents_w - if scrollbar { SCROLLBAR_OFFSET } else { 0 }
    }

    pub(super) fn visible_range(&self, items_h: i32) -> (f64, f64) {
        let e = ROW_HEIGHT as f64;
        let n = self.rows.len() as f64;
        let top = self.scroll as f64;
        let first = (top / e).trunc();
        let mut s = (first - 1.0).min(n - items_h as f64 / e);
        s -= SCROLL_BUFFER + s % LAZY_CHUNKING;
        let start = s.max(0.0);
        let last = ((top + items_h as f64) / e).trunc();
        let mut s = (last + 1.0).min(n - 1.0);
        s += SCROLL_BUFFER + LAZY_CHUNKING - s % LAZY_CHUNKING;
        (start, s)
    }

    pub fn render(&mut self, container: &mut Node, now: f64, mut measure: impl FnMut(&Node) -> i32) {
        let Some(t) = self.templates.as_ref() else { return };
        let mut root = t.root.clone();
        root.resize(container.rect.w, container.rect.h);
        root.rect.x = 0;
        root.rect.y = 0;
        let Some(contents) = root.find("table_contents") else { return };
        let contents_w = contents.rect.w;
        let contents_h = contents.rect.h;
        let header = if self.title_row { t.title_row.rect.h + t.splitter.rect.h } else { 0 };
        let items_h = contents_h - header;
        let row_width = self.row_width(contents_w, items_h);
        let total = self.rows.len() as i32 * ROW_HEIGHT;
        if self.reset_scroll {
            self.scroll = 0;
            self.reset_scroll = false;
        }
        self.scroll = self.scroll.clamp(0, (total - items_h).max(0));
        let (first, last) = self.visible_range(items_h);
        let mut rows = Vec::new();
        let top = (first * ROW_HEIGHT as f64) as i32;
        let bottom = ((self.rows.len() as f64 - 1.0 - last).max(0.0) * ROW_HEIGHT as f64) as i32;
        for (i, row) in self.rows.iter().enumerate() {
            let fi = i as f64;
            if fi < first || fi > last {
                continue;
            }
            rows.push(self.row_node(t, i, row, row_width, now, &mut measure));
        }
        let mut header_nodes = Vec::new();
        if self.title_row {
            let mut title_row = t.title_row.clone();
            title_row.rect.w = row_width;
            for c in &self.columns {
                title_row.children.push(title_node(&t.title_cell, c, (row_width as f32 * c.width_factor) as i32));
            }
            let mut splitter = t.splitter.clone();
            splitter.rect.w = row_width;
            header_nodes.push(title_row);
            header_nodes.push(splitter);
        }
        let empty = self.rows.is_empty();
        if let Some(empty_node) = root.find_mut("empty_container") {
            empty_node.rect.y = header;
            let h = contents_h + (container.rect.h - contents_h) - header;
            empty_node.resize(empty_node.rect.w, h.max(0));
            empty_node.rect.y = if self.title_row { header } else { 0 };
            empty_node.visible = empty;
        }
        if let Some(contents) = root.find_mut("table_contents") {
            let mut children = header_nodes;
            children.append(&mut contents.children);
            contents.children = children;
        }
        if let Some(items) = root.find_mut("table_items") {
            let w = items.rect.w;
            items.resize(w, items_h);
            let fits = total <= items_h;
            let bar = items.children.iter().position(ui::scrollbar::is_scrollbar);
            if let Some(i) = bar.filter(|_| fits) {
                items.children[i].visible = false;
                if let Some(list) = items.find_tag_mut("_ITEMLIST") {
                    let h = list.rect.h;
                    list.resize(w - list.rect.x, h);
                }
            }
            if let Some(list) = items.find_tag_mut("_ITEMLIST") {
                let mut spacer_top = list.children.first().cloned().unwrap_or_default();
                let mut spacer_bottom = list.children.last().cloned().unwrap_or_default();
                spacer_top.rect.h = top;
                spacer_bottom.rect.h = bottom;
                spacer_bottom.rect.w = row_width;
                let mut children = Vec::with_capacity(rows.len() + 2);
                children.push(spacer_top);
                children.append(&mut rows);
                children.push(spacer_bottom);
                list.children = children;
                list.scroll = self.scroll;
            }
        }
        container.children = vec![root];
        self.dirty = false;
    }

    fn row_node(&self, t: &Templates, i: usize, row: &R, width: i32, now: f64, measure: &mut impl FnMut(&Node) -> i32) -> Node {
        let mut node = t.row.clone();
        node.name = format!("{}r{i}_0", self.prefix).into();
        node.rect.w = width;
        let selected = self.selected.as_ref().is_some_and(|s| *s == row.id());
        let color = match (selected, self.focused) {
            (true, true) => COLOR_SELECTED_FOCUSED,
            (true, false) => COLOR_SELECTED,
            (false, _) if i.is_multiple_of(2) => COLOR_EVEN_ROW,
            (false, _) => COLOR_ODD_ROW,
        };
        node.color = Some(color);
        let id = row.id();
        for (c, column) in self.columns.iter().enumerate() {
            let cell = row.cell(c);
            let w = (width as f32 * column.width_factor) as i32;
            let mut cell_node = t.cell.clone();
            cell_node.name = self.name('c', i, c).into();
            let editing = self.editing.as_ref().filter(|e| e.row == i && e.column == c);
            let mut parts = Vec::new();
            let highlight = self.highlights.iter().find(|(hid, hc, _)| *hid == id && *hc == c).map(|(_, _, start)| now - start);
            if let Some(elapsed) = highlight {
                let mut border = t.highlight.clone();
                let total = HIGHLIGHT_MS / HIGHLIGHT_FRAME_MS;
                let count = (elapsed / HIGHLIGHT_FRAME_MS).floor().min(total);
                let s = count / total;
                let o = -(s * 1.75 - 0.7) * (s * 1.75 - 0.7) + 1.0;
                border.blend = (HIGHLIGHT_TARGET * o) as f32;
                border.visible = true;
                parts.push(border);
            }
            match (editing, cell.kind) {
                (Some(e), _) => {
                    let mut input = t.input.clone();
                    input.name = self.input_name().into();
                    input.caption = e.text.clone();
                    input.visible = true;
                    input.vars.insert("caret".into(), "true".into());
                    parts.push(input);
                }
                (None, CellKind::Text) => {
                    let mut text = t.text.clone();
                    text.vars.insert("text_color".into(), format!("0x{:06x}", cell.color & 0xFF_FFFF).into());
                    column.align.apply(&mut text);
                    let room = w - text.margins[0] - text.margins[2] - TEXT_GUTTER - (t.cell.rect.w - t.text.rect.w);
                    let mut width = |s: &str| {
                        text.caption = s.to_string();
                        measure(&text)
                    };
                    let (shown, overflow) = match cell.cut {
                        Cut::End => fit(&cell.text, room, &mut width),
                        Cut::Middle => fit_middle(&cell.text, room, &mut width),
                    };
                    if !cell.marks.is_empty() {
                        let gutter = TEXT_GUTTER / 2;
                        let left = match column.align {
                            Align::Right => w - (t.cell.rect.w - t.text.rect.w - t.text.rect.x) - t.text.margins[2] - gutter - width(&shown),
                            Align::None | Align::Center => t.text.rect.x + t.text.margins[0] + gutter,
                        };
                        parts.extend(marks::nodes(&shown, &cell.marks, left, &mut width));
                    }
                    text.caption = shown;
                    text.visible = true;
                    parts.push(text);
                    let tip = cell.tooltip.clone().or_else(|| overflow.then(|| cell.text.clone()));
                    if let Some(tip) = tip.filter(|t| !t.is_empty()) {
                        cell_node.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
                    }
                }
                (None, CellKind::Link) => {
                    let mut link = t.link.clone();
                    link.name = self.name('l', i, c).into();
                    link.visible = true;
                    if let Some(text) = link.find_mut("element_link") {
                        text.caption = cell.text.clone();
                    }
                    parts.push(link);
                    if let Some(tip) = cell.tooltip.clone() {
                        cell_node.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
                    }
                }
            }
            if let (Some(asset), Some(template)) = (cell.button, t.button.as_ref()) {
                let mut button = Node { name: self.name('b', i, c).into(), visible: true, ..template.clone() };
                if let Some(image) = button.find_mut("extra_button_bitmap") {
                    image.vars.insert("asset_uri".into(), asset.into());
                }
                parts.push(button);
            }
            cell_node.children = parts;
            cell_node.resize(w, cell_node.rect.h);
            node.children.push(cell_node);
        }
        node
    }
}

pub(super) fn title_node(template: &Node, column: &Column, width: i32) -> Node {
    let mut text = template.clone();
    text.caption = column.title.clone();
    text.rect.w = width;
    column.align.apply(&mut text);
    let rect = Rect { w: width, h: text.rect.y + text.rect.h, ..Rect::default() };
    Node { kind: "container".into(), params: PARENT_CONTEXT, rect, children: vec![text], ..Node::default() }
}

pub(super) fn fit_middle(text: &str, room: i32, mut measure: impl FnMut(&str) -> i32) -> (String, bool) {
    if text.is_empty() || measure(text) <= room {
        return (text.to_string(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let joined = |kept: usize| -> String {
        let end = kept / 2;
        chars[..kept - end].iter().copied().chain(OVERFLOW.chars()).chain(chars[chars.len() - end..].iter().copied()).collect()
    };
    let (mut low, mut high) = (0, chars.len() - 1);
    while low < high {
        let mid = (low + high).div_ceil(2);
        if measure(&joined(mid)) <= room {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (joined(low), true)
}

pub(super) fn fit(text: &str, room: i32, mut measure: impl FnMut(&str) -> i32) -> (String, bool) {
    if text.is_empty() || measure(text) <= room {
        return (text.to_string(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut low, mut high) = (0, chars.len());
    let mut candidate = String::with_capacity(text.len() + OVERFLOW.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        candidate.clear();
        candidate.extend(&chars[..mid]);
        candidate.push_str(OVERFLOW);
        if measure(&candidate) <= room {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push_str(OVERFLOW);
    (out, true)
}
