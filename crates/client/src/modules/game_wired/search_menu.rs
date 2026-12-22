use ui::layout::Node;
use ui::param::{EXPAND_TO_CHILDREN, H_STRETCH, PARENT_CONTEXT};
use ui::skin::Rect;
use ui::window::Window;

use super::form::{ControlId, Pick};
use super::hit::Hit;
use super::style::WiredStyle;
use super::{ModeMenu, NAME, Wired};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Ctx, Focus};
use crate::search::fuzzy::Query;
use crate::windows::drop_list;

pub(super) const FIELD: &str = "option_search";
const INPUT: &str = "option_search_input";
const INPUT_FIELD: &str = "field";
const HINT: &str = "option_search_hint";
const HINT_TEXT: &str = "generic.search";
const HINT_BLEND: f32 = 0.5;
const ITEM_LIST: &str = "_DROPLIST_ITEMLIST";
const MARGIN: i32 = 4;
const LIST_ITEMS: &str = "_ITEMLIST";
const ROWS_SHOWN: i32 = 12;

#[derive(Debug)]
pub(super) struct Search {
    text: String,
    menu: Node,
    anchor: Rect,
    selected: Option<usize>,
    listed: Vec<usize>,
    hint: String,
}

fn matching(items: &[String], typed: &str) -> Vec<usize> {
    let mut query = Query::new(typed);
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    let mut found: Vec<_> = items.iter().enumerate().filter_map(|(i, item)| query.find(item).map(|quality| (quality, i))).collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

impl Search {
    pub(super) fn new(menu: Node, anchor: Rect, selected: Option<usize>, hint: String) -> Self {
        let listed = (0..menu.items.len()).collect();
        Self { text: String::new(), menu, anchor, selected, listed, hint }
    }

    pub(super) fn option(&self, row: usize) -> Option<usize> {
        self.listed.get(row).copied()
    }

    fn typed(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        self.text = text.to_string();
        self.listed = matching(&self.menu.items, text);
        true
    }

    fn field(&self, style: &WiredStyle, width: i32) -> Node {
        let mut input = style.text_input();
        input.name = INPUT.into();
        let height = input.rect.h;
        input.resize(width, height);
        input.params |= H_STRETCH;
        let mut hint = style.text(false);
        if let Some(field) = input.find_mut(INPUT_FIELD) {
            field.caption.clone_from(&self.text);
            field.vars.insert("caret".into(), "true".into());
            hint.rect = field.rect;
        }
        if self.text.is_empty() {
            hint.name = HINT.into();
            hint.caption.clone_from(&self.hint);
            hint.blend = HINT_BLEND;
            input.children.push(hint);
        }
        input
    }

    pub(super) fn window(&self, ui: &UiContent, text: &mut TextCache, style: &WiredStyle, desktop: (i32, i32)) -> Window {
        let mut menu = self.menu.clone();
        menu.items = self.listed.iter().filter_map(|&i| self.menu.items.get(i).cloned()).collect();
        let selected = self.selected.and_then(|option| self.listed.iter().position(|&listed| listed == option));
        let mut window = drop_list(ui, text, &menu, self.anchor, selected, (desktop.0, i32::MAX / 2));
        let row = window.root.find_tag(LIST_ITEMS).and_then(|items| items.children.first()).map_or(0, |row| row.rect.h);
        let scrolls = self.listed.len() as i32 > ROWS_SHOWN;
        let width = window.root.rect.w;
        let mut input = self.field(style, width - 2 * MARGIN);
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
            if let Some(items) = list.find_tag_mut(LIST_ITEMS) {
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
        window
    }
}

impl Wired {
    pub(super) fn open_search(&mut self, ctx: &mut Ctx, control: ControlId, search: Search) {
        self.focused = None;
        ctx.state.focus = Some(Focus::new(NAME, FIELD, ""));
        self.show_search(ctx, control, search);
    }

    fn show_search(&mut self, ctx: &mut Ctx, control: ControlId, search: Search) {
        let (Some(boot), Some(editor)) = (ctx.state.boot.clone(), self.editor.as_ref()) else { return };
        let (ui, kind) = (&boot.content.ui, editor.form.style);
        let style = WiredStyle::new(kind, kind.template(&ui.wired_styles));
        let window = search.window(ui, &mut ctx.state.text, &style, ctx.state.ui.desktop);
        self.mode_menu = Some(ModeMenu { control, window, search: Some(search) });
    }

    pub(super) fn follow_search(&mut self, ctx: &mut Ctx) {
        let Some(menu) = self.mode_menu.as_mut().filter(|menu| menu.search.is_some()) else { return };
        let Some(text) = ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD)).map(|f| f.text.clone()) else { return };
        if !menu.search.as_mut().is_some_and(|search| search.typed(&text)) {
            return;
        }
        let (control, origin) = (menu.control, menu.window.origin);
        if let Some(search) = menu.search.take() {
            self.show_search(ctx, control, search);
        }
        if let Some(menu) = self.mode_menu.as_mut() {
            menu.window.origin = origin;
        }
    }

    pub(super) fn pick_first_found(&mut self, ctx: &mut Ctx) {
        let Some(option) = self.mode_menu.as_ref().and_then(|menu| menu.search.as_ref()?.option(0)) else { return };
        if let Some(menu) = self.mode_menu.take() {
            self.pick_option(ctx, menu.control, option);
        }
    }

    pub(super) fn pick_option(&mut self, ctx: &mut Ctx, control: ControlId, option: usize) {
        if self.editor.as_mut().and_then(|editor| editor.form.dropdown_mut(control)).is_some_and(|d| d.pick(option) == Pick::Changed) {
            self.with_control(control, |_| {});
        }
        self.leave_search(ctx);
    }

    pub(super) fn keep_searching(&mut self, ctx: &mut Ctx) {
        let Some(search) = self.mode_menu.as_ref().and_then(|menu| menu.search.as_ref()) else { return self.leave_search(ctx) };
        if ctx.state.focus.is_none() {
            ctx.state.focus = Some(Focus::new(NAME, FIELD, search.text.clone()));
        }
    }

    pub(super) fn cancel_search(&mut self, ctx: &mut Ctx) {
        self.mode_menu = None;
        self.leave_search(ctx);
    }

    fn leave_search(&mut self, ctx: &mut Ctx) {
        if self.mode_menu.is_none() && ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, FIELD)) {
            ctx.state.focus = None;
        }
    }

    pub(super) fn move_popups(&mut self, ctx: &Ctx, surface: super::Surface, by: (i32, i32)) {
        let Some(window) = self.surface(surface) else { return };
        let holds = |name: String| window.rect_of(&name).is_some();
        let list =
            self.mode_menu.as_ref().is_some_and(|menu| holds(Hit::Dropdown(menu.control).name()) || holds(Hit::Mode(menu.control).name()));
        let tree = self.hierarchy_popup.as_ref().map(|(id, _)| *id).filter(|id| holds(Hit::Dropdown(*id).name()));
        if let Some(menu) = self.mode_menu.as_mut().filter(|_| list) {
            menu.window.origin = (menu.window.origin.0 + by.0, menu.window.origin.1 + by.1);
            if let Some(search) = menu.search.as_mut() {
                (search.anchor.x, search.anchor.y) = (search.anchor.x + by.0, search.anchor.y + by.1);
            }
        }
        if let Some(id) = tree {
            self.rebuild_hierarchy(ctx, id);
        }
    }
}

pub(super) fn is_input(path: &[String]) -> bool {
    path.iter().any(|name| name == INPUT)
}

pub(super) fn hint(ctx: &Ctx) -> String {
    ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(HINT_TEXT)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn groups_are_found_in_any_case_without_accents_and_the_closest_first() {
        let groups = names(&["Other World", "[OT] Maestría", "Cafetería", "Test", "Wired Test Zone"]);
        assert_eq!(matching(&groups, ""), [0, 1, 2, 3, 4]);
        assert_eq!(matching(&groups, "MAESTRIA"), [1]);
        assert_eq!(matching(&groups, "test"), [3, 4]);
        assert_eq!(matching(&groups, "zone wired"), [4]);
        assert!(matching(&groups, "qqqq").is_empty());
    }

    #[test]
    fn a_row_of_the_filtered_list_stands_for_its_own_option() {
        let menu = Node { items: names(&["Admin", "Mina", "Test"]), ..Node::default() };
        let mut search = Search::new(menu, Rect::default(), Some(0), String::new());
        assert_eq!((search.option(2), search.typed("min"), search.typed("min")), (Some(2), true, false));
        assert_eq!(search.listed, [0, 1]);
        assert!(search.typed("mina"));
        assert_eq!((search.option(0), search.option(1)), (Some(1), None));
    }
}
