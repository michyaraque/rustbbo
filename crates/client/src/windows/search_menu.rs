use ui::layout::Node;
use ui::param::{EXPAND_TO_CHILDREN, PARENT_CONTEXT};
use ui::scrollbar::Range;
use ui::skin::Rect;
use ui::tag;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::search::fuzzy::matching;
use crate::windows::drop_list;

const ITEM_LIST: &str = "_DROPLIST_ITEMLIST";
const MARGIN: i32 = 4;

#[derive(Debug)]
pub struct SearchMenu {
    pub text: String,
    pub anchor: Rect,
    menu: Node,
    selected: Option<usize>,
    listed: Vec<usize>,
}

impl SearchMenu {
    pub fn new(menu: Node, anchor: Rect, selected: Option<usize>) -> Self {
        let listed = (0..menu.items.len()).collect();
        Self { text: String::new(), anchor, menu, selected, listed }
    }

    pub fn option(&self, row: usize) -> Option<usize> {
        self.listed.get(row).copied()
    }

    pub fn typed(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        text.clone_into(&mut self.text);
        self.listed = matching(&self.menu.items, text);
        true
    }

    pub fn window(
        &self,
        (ui, text): (&UiContent, &mut TextCache),
        desktop: (i32, i32),
        rows_shown: i32,
        field: impl FnOnce(i32, &mut TextCache) -> Option<Node>,
    ) -> Option<Window> {
        let mut menu = self.menu.clone();
        menu.items = self.listed.iter().filter_map(|&i| self.menu.items.get(i).cloned()).collect();
        let selected = self.selected.and_then(|option| self.listed.iter().position(|&listed| listed == option));
        let mut window = drop_list(ui, text, &menu, self.anchor, selected, (desktop.0, i32::MAX / 2));
        let row = window.root.find_tag(tag::ITEMLIST).and_then(|items| items.children.first()).map_or(0, |row| row.rect.h);
        let scrolls = self.listed.len() as i32 > rows_shown;
        let width = window.root.rect.w;
        let mut input = field(width - 2 * MARGIN, text)?;
        (input.rect.x, input.rect.y) = (MARGIN, MARGIN);
        let lowered = input.rect.h + MARGIN;
        let border = window.root.find(ITEM_LIST).map_or(0, |list| list.rect.y);
        let height = if scrolls { rows_shown * row + 2 * border } else { window.root.rect.h };
        window.root.params &= !EXPAND_TO_CHILDREN;
        window.root.resize(width, height + lowered);
        if let Some(list) = window.root.find_mut(ITEM_LIST) {
            list.params &= !EXPAND_TO_CHILDREN;
            list.resize(list.rect.w, height - 2 * border);
            list.rect.y = border + lowered;
            if let Some(items) = list.find_tag_mut(tag::ITEMLIST) {
                let width = items.rect.w;
                for row in items.children.iter_mut().filter(|_| scrolls) {
                    row.params |= PARENT_CONTEXT;
                    row.resize(row.rect.w.min(width), row.rect.h);
                }
            }
        }
        window.root.children.push(input);
        window.origin = (self.anchor.x, self.anchor.y.min(desktop.1 - height - lowered).max(0));
        window.arrange();
        if let (Some(at), Some(items)) = (selected.filter(|_| scrolls), window.root.find_tag_mut(tag::ITEMLIST)) {
            let most = Range::of(items).max();
            items.scroll = (at as i32 * row - rows_shown / 2 * row).clamp(0, most);
        }
        Some(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_row_of_the_filtered_list_stands_for_its_own_option() {
        let menu = Node { items: names(&["Admin", "Mina", "Test"]), ..Node::default() };
        let mut search = SearchMenu::new(menu, Rect::default(), Some(0));
        assert_eq!((search.option(2), search.typed("min"), search.typed("min")), (Some(2), true, false));
        assert_eq!(search.listed, [0, 1]);
        assert!(search.typed("mina"));
        assert_eq!((search.option(0), search.option(1)), (Some(1), None));
        assert!(search.typed("zzzz") && search.option(0).is_none());
    }
}
