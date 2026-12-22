use ahash::AHashMap;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

const ROW_HEIGHT: i32 = 20;
const SCROLLBAR_OFFSET: i32 = 21;
const LAZY_CHUNKING: f64 = 30.0;
const SCROLL_BUFFER: f64 = 2.0;
const COLOR_SELECTED_FOCUSED: u32 = 12116732;
const COLOR_SELECTED: u32 = 13750737;
const COLOR_EVEN_ROW: u32 = 15395562;
const COLOR_ODD_ROW: u32 = 16382457;
const HIGHLIGHT_MS: f64 = 500.0;
const HIGHLIGHT_FRAME_MS: f64 = 1000.0 / 60.0;
const HIGHLIGHT_TARGET: f64 = 0.35;
const OVERFLOW: &str = "...";
const TEXT_GUTTER: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    Text,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub kind: CellKind,
    pub text: String,
    pub editable: bool,
    pub inspectable: bool,
    pub field_value: Option<String>,
    pub highlight_on_change: bool,
    pub tooltip: Option<String>,
    pub color: u32,
    pub button: Option<&'static str>,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind: CellKind::Text,
            text: text.into(),
            editable: false,
            inspectable: false,
            field_value: None,
            highlight_on_change: false,
            tooltip: None,
            color: 0,
            button: None,
        }
    }

    pub fn link(text: impl Into<String>) -> Self {
        Self { kind: CellKind::Link, ..Self::text(text) }
    }

    pub fn inspectable(mut self, editable: bool, field_value: Option<String>) -> Self {
        self.editable = editable;
        self.inspectable = true;
        self.field_value = field_value;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>, color: u32) -> Self {
        self.tooltip = Some(tooltip.into());
        self.color = color;
        self
    }

    pub fn colored(mut self, color: u32) -> Self {
        self.color = color;
        self
    }

    pub fn with_button(mut self, asset: &'static str) -> Self {
        self.button = Some(asset);
        self
    }

    pub fn highlight(mut self, on_change: bool) -> Self {
        self.highlight_on_change = on_change;
        self
    }

    fn input_value(&self) -> String {
        match (&self.field_value, self.editable || self.inspectable) {
            (Some(v), _) => v.clone(),
            (None, true) => self.text.clone(),
            (None, false) => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    None,
    Right,
    Center,
}

impl Align {
    fn apply(self, node: &mut Node) {
        let value = match self {
            Self::None => "none",
            Self::Right => "right",
            Self::Center => "center",
        };
        node.vars.insert("auto_size".into(), value.into());
    }
}

#[derive(Debug, Clone)]
pub struct Column {
    pub title: String,
    pub width_factor: f32,
    pub align: Align,
}

impl Column {
    pub fn new(title: impl Into<String>, width_factor: f32, align: Align) -> Self {
        Self { title: title.into(), width_factor, align }
    }
}

pub trait TableRow {
    fn id(&self) -> String;
    fn cell(&self, column: usize) -> Cell;
    fn updated(&self, column: usize, old: &Self) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableEvent {
    Selected(Option<usize>),
    Clicked(usize),
    Link(usize, usize),
    Button(usize),
    Edit { row: usize, column: usize, value: String },
}

#[derive(Debug, Clone)]
struct Templates {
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
    fn new(template: &Node) -> Option<Self> {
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

struct Editing {
    row: usize,
    column: usize,
    text: String,
    editable: bool,
}

pub struct Table<R> {
    prefix: &'static str,
    templates: Option<Templates>,
    columns: Vec<Column>,
    title_row: bool,
    can_select: bool,
    rows: Vec<R>,
    selected: Option<String>,
    focused: bool,
    scroll: i32,
    reset_scroll: bool,
    editing: Option<Editing>,
    highlights: Vec<(String, usize, f64)>,
    dirty: bool,
}

impl<R: TableRow> Table<R> {
    pub fn new(template: &Node, prefix: &'static str, columns: Vec<Column>, title_row: bool, can_select: bool) -> Self {
        Self {
            prefix,
            templates: Templates::new(template),
            columns,
            title_row,
            can_select,
            rows: Vec::new(),
            selected: None,
            focused: false,
            scroll: 0,
            reset_scroll: false,
            editing: None,
            highlights: Vec::new(),
            dirty: true,
        }
    }

    pub fn rows(&self) -> &[R] {
        &self.rows
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn selected_index(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.rows.iter().position(|r| &r.id() == id)
    }

    pub fn selected(&self) -> Option<&R> {
        self.selected_index().map(|i| &self.rows[i])
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn reset_scrolling_next_update(&mut self) {
        self.reset_scroll = true;
    }

    pub fn set_rows(&mut self, rows: Vec<R>, now: f64) -> Option<TableEvent> {
        if rows.is_empty() {
            return self.clear();
        }
        let known: AHashMap<String, usize> = self.rows.iter().enumerate().map(|(i, o)| (o.id(), i)).collect();
        for row in rows.iter().filter(|_| !known.is_empty()) {
            let id = row.id();
            let Some(old) = known.get(&id).and_then(|i| self.rows.get(*i)) else { continue };
            for c in 0..self.columns.len() {
                if row.updated(c, old) {
                    if self.editing.as_ref().is_some_and(|e| e.column == c && self.rows.get(e.row).is_some_and(|r| r.id() == id)) {
                        continue;
                    }
                    if row.cell(c).highlight_on_change {
                        self.highlights.retain(|(hid, hc, _)| !(hid == &id && *hc == c));
                        self.highlights.push((id.clone(), c, now));
                    }
                }
            }
        }
        let lost = self.selected.as_ref().is_some_and(|s| !rows.iter().any(|r| &r.id() == s));
        self.rows = rows;
        self.dirty = true;
        if lost {
            self.selected = None;
            return Some(TableEvent::Selected(None));
        }
        None
    }

    pub fn clear(&mut self) -> Option<TableEvent> {
        self.rows.clear();
        self.editing = None;
        self.highlights.clear();
        self.dirty = true;
        self.selected.take().map(|_| TableEvent::Selected(None))
    }

    pub fn try_select(&mut self, index: Option<usize>) -> Option<TableEvent> {
        if !self.can_select {
            return None;
        }
        let id = index.and_then(|i| self.rows.get(i)).map(R::id);
        if id.is_some() && id == self.selected {
            return None;
        }
        let changed = self.selected.is_some() || id.is_some();
        self.selected = id;
        self.dirty = true;
        changed.then(|| TableEvent::Selected(self.selected_index()))
    }

    fn name(&self, kind: char, row: usize, column: usize) -> String {
        format!("{}{kind}{row}_{column}", self.prefix)
    }

    fn parse(&self, name: &str) -> Option<(char, usize, usize)> {
        let rest = name.strip_prefix(self.prefix)?;
        let kind = rest.chars().next()?;
        let (row, column) = rest[1..].split_once('_')?;
        Some((kind, row.parse().ok()?, column.parse().ok()?))
    }

    pub fn row_at(&self, path: &[String]) -> Option<usize> {
        path.iter().rev().find_map(|name| self.parse(name)).map(|(_, row, _)| row)
    }

    pub fn owns(&self, path: &[String]) -> bool {
        path.iter().any(|p| p.starts_with(self.prefix))
    }

    pub fn press(&mut self, path: &[String]) -> Vec<TableEvent> {
        let mut out = Vec::new();
        let Some((_, row, _)) = path.iter().rev().find_map(|p| self.parse(p)) else {
            self.click_away();
            return out;
        };
        out.push(TableEvent::Clicked(row));
        self.focused = true;
        self.dirty = true;
        out.extend(self.try_select(Some(row)));
        out
    }

    pub fn press_or_away(&mut self, path: &[String]) -> Vec<TableEvent> {
        if self.owns(path) {
            return self.press(path);
        }
        self.click_away();
        Vec::new()
    }

    pub fn click_away(&mut self) {
        if self.focused {
            self.focused = false;
            self.dirty = true;
        }
    }

    pub fn click(&self, path: &[String]) -> Option<TableEvent> {
        let (kind, row, column) = path.iter().rev().find_map(|p| self.parse(p))?;
        match kind {
            'l' => Some(TableEvent::Link(row, column)),
            'b' => Some(TableEvent::Button(row)),
            _ => None,
        }
    }

    pub fn double_click(&mut self, path: &[String]) -> Option<String> {
        let (_, row, column) = path.iter().rev().find_map(|p| self.parse(p))?;
        let cell = self.rows.get(row)?.cell(column);
        if !cell.inspectable && !cell.editable {
            return None;
        }
        let text = cell.input_value();
        self.editing = Some(Editing { row, column, text: text.clone(), editable: cell.editable });
        self.dirty = true;
        Some(text)
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(e) = self.editing.as_mut().filter(|e| e.editable && e.text != text) {
            e.text = text.to_string();
            self.dirty = true;
        }
    }

    pub fn submit(&mut self) -> Option<TableEvent> {
        let e = self.editing.take()?;
        self.dirty = true;
        e.editable.then_some(TableEvent::Edit { row: e.row, column: e.column, value: e.text })
    }

    pub fn cancel_edit(&mut self) {
        if self.editing.take().is_some() {
            self.dirty = true;
        }
    }

    pub fn input_name(&self) -> String {
        format!("{}input", self.prefix)
    }

    pub fn sync_scroll(&mut self, container: &Node) {
        let Some(items) = container.find("table_items").and_then(|n| n.find_tag("_ITEMLIST")) else { return };
        if items.scroll != self.scroll {
            self.scroll = items.scroll;
            self.dirty = true;
        }
    }

    pub fn animate(&mut self, now: f64) -> bool {
        let before = self.highlights.len();
        self.highlights.retain(|(_, _, start)| now - start < HIGHLIGHT_MS);
        let animating = !self.highlights.is_empty();
        if animating || before != self.highlights.len() {
            self.dirty = true;
        }
        animating
    }

    fn row_width(&self, contents_w: i32, items_h: i32) -> i32 {
        let scrollbar = self.rows.len() as i32 * ROW_HEIGHT > items_h;
        contents_w - if scrollbar { SCROLLBAR_OFFSET } else { 0 }
    }

    fn visible_range(&self, items_h: i32) -> (f64, f64) {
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
                    let (shown, overflow) = fit(&cell.text, room, |s| {
                        text.caption = s.to_string();
                        measure(&text)
                    });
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

fn title_node(template: &Node, column: &Column, width: i32) -> Node {
    let mut text = template.clone();
    text.caption = column.title.clone();
    text.rect.w = width;
    column.align.apply(&mut text);
    let rect = Rect { w: width, h: text.rect.y + text.rect.h, ..Rect::default() };
    Node { kind: "container".into(), params: PARENT_CONTEXT, rect, children: vec![text], ..Node::default() }
}

fn fit(text: &str, room: i32, mut measure: impl FnMut(&str) -> i32) -> (String, bool) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Row(&'static str, i32);

    impl TableRow for Row {
        fn id(&self) -> String {
            self.0.into()
        }
        fn cell(&self, _: usize) -> Cell {
            Cell::text(self.1.to_string()).highlight(true)
        }
        fn updated(&self, _: usize, old: &Self) -> bool {
            self.1 != old.1
        }
    }

    fn table() -> Table<Row> {
        Table::new(&Node::default(), "t_", vec![Column::new("a", 1.0, Align::None)], true, true)
    }

    #[test]
    fn selection_follows_the_row_id_and_drops_when_the_row_goes() {
        let mut t = table();
        t.set_rows(vec![Row("a", 1), Row("b", 2)], 0.0);
        assert_eq!(t.try_select(Some(1)), Some(TableEvent::Selected(Some(1))));
        assert_eq!(t.try_select(Some(1)), None);
        t.set_rows(vec![Row("x", 0), Row("a", 1), Row("b", 2)], 0.0);
        assert_eq!(t.selected_index(), Some(2));
        assert_eq!(t.set_rows(vec![Row("a", 1)], 0.0), Some(TableEvent::Selected(None)));
    }

    #[test]
    fn changed_cells_highlight_for_half_a_second() {
        let mut t = table();
        t.set_rows(vec![Row("a", 1)], 0.0);
        t.set_rows(vec![Row("a", 2)], 100.0);
        assert!(t.animate(200.0));
        assert!(!t.animate(700.0));
    }

    #[test]
    fn hits_decode_row_and_column_from_names() {
        let mut t = table();
        t.set_rows(vec![Row("a", 1), Row("b", 2)], 0.0);
        let path = vec!["root".to_string(), "t_r1_0".into(), "t_l1_0".into()];
        assert_eq!(t.click(&path), Some(TableEvent::Link(1, 0)));
        assert_eq!(t.press(&path), vec![TableEvent::Clicked(1), TableEvent::Selected(Some(1))]);
    }

    #[test]
    fn columns_align_their_text_and_not_their_node() {
        let mut node = Node { kind: "text".into(), ..Node::default() };
        for (align, expected) in [(Align::None, "none"), (Align::Right, "right"), (Align::Center, "center")] {
            align.apply(&mut node);
            assert_eq!((node.var("auto_size"), node.params), (Some(expected), 0));
        }
    }

    #[test]
    fn titles_keep_the_width_of_their_column() {
        let template = Node { rect: Rect::new(0, 2, 100, 17), ..Node::default() };
        let title = title_node(&template, &Column::new("Points", 0.2, Align::Center), 126);
        assert_eq!((title.rect.w, title.rect.h, title.children[0].rect.y), (126, 19, 2));
        assert_eq!(title.children[0].var("auto_size"), Some("center"));
    }

    #[test]
    fn overflowing_text_is_cut_with_an_ellipsis() {
        let width = |s: &str| s.chars().count() as i32 * 5;
        assert_eq!(fit("short", 40, width), ("short".into(), false));
        assert_eq!(fit("a long caption", 40, width), ("a lon...".into(), true));
    }

    #[test]
    fn the_visible_range_is_chunked_like_the_reference() {
        let mut t = table();
        t.set_rows((0..100).map(|i| Row(Box::leak(i.to_string().into_boxed_str()), i)).collect(), 0.0);
        assert_eq!(t.visible_range(143), (0.0, 32.0));
    }
}
