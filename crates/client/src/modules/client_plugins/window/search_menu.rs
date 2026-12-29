use ui::layout::Node;
use ui::param::{EXPAND_TO_CHILDREN, PARENT_CONTEXT};
use ui::scrollbar::Range;
use ui::skin::Rect;
use ui::tag;
use ui::window::{Caret, Window};

use super::elements::{element, named, sized, style, wide};
use super::names::Name;
use super::style::{LINE_HEIGHT, STYLE};
use crate::host::Ctx;
use crate::search::fuzzy::matching;
use crate::windows::{drop_list, dropdown};

pub const FIELD: &str = "plugin_menu_search";
pub const SEARCHED_FROM: usize = 10;
const ROWS_SHOWN: i32 = 10;
const SEARCH_ID: u32 = u32::MAX;
const ITEM_LIST: &str = "_DROPLIST_ITEMLIST";
const MARGIN: i32 = 4;

pub struct Search {
    menu: Node,
    anchor: Rect,
    selected: Option<usize>,
    typed: String,
    listed: Vec<usize>,
}

impl Search {
    pub fn new(menu: Node, anchor: Rect, selected: Option<usize>) -> Self {
        let listed = (0..menu.items.len()).collect();
        Self { menu, anchor, selected, typed: String::new(), listed }
    }

    pub fn typed(&mut self, text: &str) -> bool {
        if self.typed == text {
            return false;
        }
        text.clone_into(&mut self.typed);
        self.listed = matching(&self.menu.items, text);
        true
    }

    pub fn first(&self) -> Option<usize> {
        self.listed.first().copied()
    }

    pub fn picked(&self, window: &Window, x: i32, y: i32) -> Option<usize> {
        dropdown::picked(window, x, y).and_then(|row| self.listed.get(row).copied())
    }

    fn field(&self, ctx: &mut Ctx, width: i32) -> Option<Node> {
        let boot = ctx.state.boot.clone()?;
        let write = sized(named(element("input", "write skin-3"), Name::Field(SEARCH_ID)), (width - 8, LINE_HEIGHT + 2));
        let field = wide(element("ui-border", "field skin-3"), width).holding([element("div", "hole").holding([write])]);
        let mut node = ctx.state.views.compose(vec![field, style(STYLE)], &boot.content.ui, &mut ctx.state.text).ok()?;
        if let Some(write) = node.find_mut(&Name::Field(SEARCH_ID).to_string()) {
            write.caption.clone_from(&self.typed);
            write.set_caret(Caret::Shown);
        }
        Some(node)
    }

    pub fn window(&self, ctx: &mut Ctx) -> Option<Window> {
        let boot = ctx.state.boot.clone()?;
        let desktop = ctx.state.ui.desktop;
        let mut menu = self.menu.clone();
        menu.items = self.listed.iter().filter_map(|&i| self.menu.items.get(i).cloned()).collect();
        let selected = self.selected.and_then(|option| self.listed.iter().position(|&listed| listed == option));
        let mut window = drop_list(&boot.content.ui, &mut ctx.state.text, &menu, self.anchor, selected, (desktop.0, i32::MAX / 2));
        let row = window.root.find_tag(tag::ITEMLIST).and_then(|items| items.children.first()).map_or(0, |row| row.rect.h);
        let scrolls = self.listed.len() as i32 > ROWS_SHOWN;
        let width = window.root.rect.w;
        let mut input = self.field(ctx, width - 2 * MARGIN)?;
        (input.rect.x, input.rect.y) = (MARGIN, MARGIN);
        let lowered = input.rect.h + MARGIN;
        let border = window.root.find(ITEM_LIST).map_or(0, |list| list.rect.y);
        let height = if scrolls { ROWS_SHOWN * row + 2 * border } else { window.root.rect.h };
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
            items.scroll = (at as i32 * row - ROWS_SHOWN / 2 * row).clamp(0, most);
        }
        Some(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_found_row_picks_its_own_option_and_enter_picks_the_first() {
        let menu = Node { items: ["Lobby", "Pool", "Cafe Lobby", "Garden"].map(String::from).to_vec(), ..Node::default() };
        let mut search = Search::new(menu, Rect::default(), Some(1));
        assert_eq!((search.first(), search.typed("lobby"), search.typed("lobby")), (Some(0), true, false));
        assert_eq!(search.listed, [0, 2]);
        assert!(search.typed("cafe"));
        assert_eq!(search.first(), Some(2));
        assert!(search.typed("zzzz") && search.first().is_none());
    }
}
