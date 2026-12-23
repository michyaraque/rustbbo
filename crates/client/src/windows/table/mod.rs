mod cell;
mod input;
mod marks;
mod render;

use ahash::AHashMap;
use ui::layout::Node;

use self::input::Editing;
use self::render::Templates;

pub use self::cell::{Align, Cell, CellKind, Column, Cut};
pub use self::input::TableEvent;

const HIGHLIGHT_MS: f64 = 500.0;

pub trait TableRow {
    fn id(&self) -> String;
    fn cell(&self, column: usize) -> Cell;
    fn updated(&self, column: usize, old: &Self) -> bool;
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

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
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
}

#[cfg(test)]
mod tests {
    use super::render::{fit, fit_middle, title_node};
    use super::*;
    use ui::skin::Rect;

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
    fn a_long_name_can_be_cut_in_the_middle_to_keep_its_end() {
        let width = |s: &str| s.chars().count() as i32 * 5;
        assert_eq!(fit_middle("score.day", 45, width), ("score.day".into(), false));
        assert_eq!(fit_middle("score.creation_time.day", 65, width), ("score...e.day".into(), true));
        assert_eq!(fit_middle("score.creation_time.day", 5, width).0, "...");
    }

    #[test]
    fn the_visible_range_is_chunked_like_the_reference() {
        let mut t = table();
        t.set_rows((0..100).map(|i| Row(Box::leak(i.to_string().into_boxed_str()), i)).collect(), 0.0);
        assert_eq!(t.visible_range(143), (0.0, 32.0));
    }
}
