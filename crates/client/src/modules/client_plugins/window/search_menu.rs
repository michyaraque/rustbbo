use ui::layout::Node;
use ui::skin::Rect;
use ui::window::{Caret, Window};

use super::elements::{element, named, sized, style, wide};
use super::names::Name;
use super::style::{LINE_HEIGHT, STYLE};
use crate::host::{Ctx, Focus};
use crate::modules::client_plugins::NAME;
use crate::windows::dropdown;
use crate::windows::search_menu::SearchMenu;

pub const FIELD: &str = "plugin_menu_search";
pub const SEARCHED_FROM: usize = 10;
const ROWS_SHOWN: i32 = 10;
const SEARCH_ID: u32 = u32::MAX;

pub struct Search(SearchMenu);

pub fn keep_searching(ctx: &mut Ctx, searching: Option<&str>) {
    let is_ours = ctx.state.focus.as_ref().is_some_and(|focus| focus.is(NAME, FIELD));
    match searching {
        None if is_ours => ctx.state.focus = None,
        Some(text) if ctx.state.focus.is_none() => ctx.state.focus = Some(Focus::new(NAME, FIELD, text)),
        _ => {}
    }
}

impl Search {
    pub fn new(menu: Node, anchor: Rect, selected: Option<usize>) -> Self {
        Self(SearchMenu::new(menu, anchor, selected))
    }

    pub fn text(&self) -> &str {
        &self.0.text
    }

    pub fn typed(&mut self, text: &str) -> bool {
        self.0.typed(text)
    }

    pub fn first(&self) -> Option<usize> {
        self.0.option(0)
    }

    pub fn picked(&self, window: &Window, x: i32, y: i32) -> Option<usize> {
        dropdown::picked(window, x, y).and_then(|row| self.0.option(row))
    }

    pub fn window(&self, ctx: &mut Ctx) -> Option<Window> {
        let boot = ctx.state.boot.clone()?;
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let views = &mut state.views;
        let field = |width: i32, text: &mut _| {
            let write = sized(named(element("input", "write skin-3"), Name::Field(SEARCH_ID)), (width - 8, LINE_HEIGHT + 2));
            let field = wide(element("ui-border", "field skin-3"), width).holding([element("div", "hole").holding([write])]);
            let mut node = views.compose(vec![field, style(STYLE)], ui, text).ok()?;
            if let Some(write) = node.find_mut(&Name::Field(SEARCH_ID).to_string()) {
                write.caption.clone_from(&self.0.text);
                write.set_caret(Caret::Shown);
            }
            Some(node)
        };
        self.0.window((ui, &mut state.text), state.ui.desktop, ROWS_SHOWN, field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;

    #[test]
    fn the_search_keeps_the_keyboard_and_lets_go_of_it_only_when_no_window_searches() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        keep_searching(&mut ctx, Some("lob"));
        assert_eq!(
            ctx.state.focus.as_ref().map(|focus| (focus.field, focus.text.as_str())),
            Some((FIELD, "lob")),
            "a press beside the field"
        );
        ctx.state.focus = Some(Focus::new(NAME, FIELD, "new"));
        keep_searching(&mut ctx, Some("new"));
        assert_eq!(ctx.state.focus.as_ref().map(|focus| focus.text.as_str()), Some("new"), "the search of another window keeps it");
        ctx.state.focus = Some(Focus::new("chat", "line", "hi"));
        keep_searching(&mut ctx, Some("lob"));
        assert!(ctx.state.focus.as_ref().is_some_and(|focus| focus.is("chat", "line")), "another field keeps it");
        ctx.state.focus = Some(Focus::new(NAME, FIELD, "lob"));
        keep_searching(&mut ctx, None);
        assert!(ctx.state.focus.is_none(), "once every search is closed");
    }
}
