use ui::layout::Node;
use ui::window::Window;

use super::visits::Visit;

const PADDING: i32 = 5;
const SPACING: i32 = 2;
const ITEM: &str = "history_item_";
const NAME: &str = "room_name";
const OVERFLOW: &str = "overflow_replace";
const ELLIPSIS: &str = "...";
const BLANKS: [char; 6] = ['\u{115F}', '\u{1160}', '\u{200B}', '\u{2800}', '\u{3164}', '\u{FFA0}'];

fn aligned(name: &str) -> &str {
    name.trim_matches(|c: char| c.is_whitespace() || BLANKS.contains(&c))
}

fn rows_above(toolbar_top: i32, row_height: i32) -> usize {
    let rows = (toolbar_top - 3 * PADDING + SPACING) / (row_height + SPACING).max(1);
    usize::try_from(rows).unwrap_or(0).max(1)
}

pub struct HistoryList {
    pub window: Window,
    item: Node,
    visits: Vec<Visit>,
    rows: usize,
}

impl HistoryList {
    pub fn new(frame: &Node, item: &Node) -> Self {
        let mut item = item.clone();
        item.rect.w = frame.rect.w - 2 * PADDING;
        let width = item.rect.w;
        if let Some(label) = item.find_mut(NAME) {
            label.rect.w = width - label.rect.x;
            label.vars.insert(OVERFLOW.into(), ELLIPSIS.into());
        }
        Self { window: Window::new(frame.clone()), item, visits: Vec::new(), rows: usize::MAX }
    }

    pub fn populate(&mut self, visits: Vec<Visit>) {
        self.visits = visits;
        self.fill();
    }

    fn shown(&self) -> &[Visit] {
        &self.visits[self.visits.len().saturating_sub(self.rows)..]
    }

    fn fill(&mut self) {
        let mut top = PADDING;
        let mut rows = Vec::with_capacity(self.shown().len());
        for (i, visit) in self.shown().iter().enumerate() {
            let mut node = self.item.clone();
            node.name = format!("{ITEM}{i}").into();
            if let Some(label) = node.find_mut(NAME) {
                label.caption = aligned(&visit.room_name).to_owned();
            }
            (node.rect.x, node.rect.y) = (PADDING, top);
            top += node.rect.h + SPACING;
            rows.push(node);
        }
        let root = &mut self.window.root;
        root.rect.h = if rows.is_empty() { 2 * PADDING } else { top - SPACING + 2 * PADDING };
        root.children = rows;
    }

    pub fn place(&mut self, right: i32, toolbar_top: i32) {
        let rows = rows_above(toolbar_top, self.item.rect.h);
        if std::mem::replace(&mut self.rows, rows) != rows {
            self.fill();
        }
        let rect = self.window.root.rect;
        self.window.origin = (right - rect.w - rect.x, toolbar_top - rect.h - rect.y);
    }

    pub fn flat_at(&self, path: &[String]) -> Option<i32> {
        path.iter()
            .find_map(|p| p.strip_prefix(ITEM))
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| Some(self.shown().get(i)?.flat_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_HTML: &str = r#"<ui-border theme="classic" class="absolute skin-2 border1"/>

        <style>
        .border1 {
          width: 152px;
          height: 97px;
        }
        </style>"#;
    const ITEM_HTML: &str = r#"<ui-region theme="classic" class="absolute skin-3 region1" params="input_event_processor">
          <label id="room_name" class="skin-3" params="use_parent_graphic_context">x</label>
        </ui-region>

        <style>
        .region1 {
          width: 169px;
          height: 24px;
        }

        #room_name {
          left: 3px;
          top: 3px;
          width: 145px;
          height: 17px;
        }
        </style>"#;

    fn list(names: &[&str]) -> HistoryList {
        let mut list = HistoryList::new(&crate::views::fixture(FRAME_HTML), &crate::views::fixture(ITEM_HTML));
        list.populate((1..).zip(names).map(|(flat_id, name)| Visit { flat_id, room_name: (*name).into() }).collect());
        list
    }

    fn names(list: &HistoryList) -> Vec<&str> {
        list.window.root.children.iter().filter_map(|row| Some(row.find(NAME)?.caption.as_str())).collect()
    }

    #[test]
    fn items_stack_with_padding_and_map_back_to_flats() {
        assert_eq!(list(&[]).window.root.rect.h, 10);
        let mut list = list(&["first", "second"]);
        let ys: Vec<i32> = list.window.root.children.iter().map(|c| c.rect.y).collect();
        assert_eq!(ys, [5, 31]);
        assert_eq!(list.window.root.rect.h, 31 + 24 + 10);
        assert_eq!(names(&list), ["first", "second"]);
        assert_eq!(list.flat_at(&["history_item_1".into(), NAME.into()]), Some(2));
        list.place(200, 500);
        assert_eq!(list.window.origin, (48, 500 - 65));
    }

    #[test]
    fn long_names_are_cut_inside_the_panel() {
        let list = list(&["a room with a name much longer than the panel"]);
        let (panel, row) = (&list.window.root, &list.window.root.children[0]);
        let label = row.find(NAME).unwrap();
        assert!(row.rect.x + row.rect.w <= panel.rect.w - PADDING);
        assert!(label.rect.x + label.rect.w <= row.rect.w);
        assert_eq!(label.var(OVERFLOW), Some(ELLIPSIS));
    }

    #[test]
    fn names_that_begin_with_blanks_start_with_the_others() {
        assert_eq!(names(&list(&["   \u{3164}\u{2800} Flag hunt ", "Maze"])), ["Flag hunt", "Maze"]);
    }

    #[test]
    fn only_the_latest_rooms_that_fit_above_the_toolbar_are_listed() {
        let mut list = list(&["one", "two", "three", "four"]);
        list.place(200, 95);
        assert_eq!(names(&list), ["two", "three", "four"]);
        assert_eq!((list.window.origin.1, list.flat_at(&["history_item_0".into()])), (4, Some(2)));
        list.place(200, 500);
        assert_eq!(names(&list).len(), 4);
    }
}
