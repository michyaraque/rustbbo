use ui::layout::Node;
use ui::param::H_STRETCH;
use ui::skin::Rect;
use ui::window::{Caret, Window};

use super::form::{ControlId, Pick};
use super::hit::Hit;
use super::style::WiredStyle;
use super::{ModeMenu, NAME, Wired};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Ctx, Focus};
use crate::windows::path::has;
use crate::windows::search_menu::SearchMenu;

pub(super) const FIELD: &str = "option_search";
const INPUT: &str = "option_search_input";
const INPUT_FIELD: &str = "field";
const HINT: &str = "option_search_hint";
const HINT_TEXT: &str = "generic.search";
const HINT_BLEND: f32 = 0.5;
const ROWS_SHOWN: i32 = 12;

#[derive(Debug)]
pub(super) struct Search {
    list: SearchMenu,
    hint: String,
}

impl Search {
    pub(super) fn new(menu: Node, anchor: Rect, selected: Option<usize>, hint: String) -> Self {
        Self { list: SearchMenu::new(menu, anchor, selected), hint }
    }

    pub(super) fn option(&self, row: usize) -> Option<usize> {
        self.list.option(row)
    }

    fn typed(&mut self, text: &str) -> bool {
        self.list.typed(text)
    }

    fn field(&self, style: &WiredStyle, width: i32) -> Node {
        let mut input = style.text_input();
        input.name = INPUT.into();
        let height = input.rect.h;
        input.resize(width, height);
        input.params |= H_STRETCH;
        let mut hint = style.text(false);
        if let Some(field) = input.find_mut(INPUT_FIELD) {
            field.caption.clone_from(&self.list.text);
            field.set_caret(Caret::Shown);
            hint.rect = field.rect;
        }
        if self.list.text.is_empty() {
            hint.name = HINT.into();
            hint.caption.clone_from(&self.hint);
            hint.blend = HINT_BLEND;
            input.children.push(hint);
        }
        input
    }

    pub(super) fn window(&self, ui: &UiContent, text: &mut TextCache, style: &WiredStyle, desktop: (i32, i32)) -> Option<Window> {
        self.list.window((ui, text), desktop, ROWS_SHOWN, |width, _| Some(self.field(style, width)))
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
        let Some(window) = search.window(ui, &mut ctx.state.text, &style, ctx.state.ui.desktop) else { return };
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
            ctx.state.focus = Some(Focus::new(NAME, FIELD, search.list.text.clone()));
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

    pub(super) fn move_popups(&mut self, surface: super::Surface, by: (i32, i32)) {
        let Some(window) = self.surface(surface) else { return };
        let holds = |name: String| window.rect_of(&name).is_some();
        let list =
            self.mode_menu.as_ref().is_some_and(|menu| holds(Hit::Dropdown(menu.control).name()) || holds(Hit::Mode(menu.control).name()));
        let tree = self.hierarchy_popup.as_ref().map(|(id, _)| *id).filter(|id| holds(Hit::Dropdown(*id).name()));
        if let Some(menu) = self.mode_menu.as_mut().filter(|_| list) {
            menu.window.origin = (menu.window.origin.0 + by.0, menu.window.origin.1 + by.1);
            if let Some(search) = menu.search.as_mut() {
                let anchor = &mut search.list.anchor;
                (anchor.x, anchor.y) = (anchor.x + by.0, anchor.y + by.1);
            }
        }
        if let Some((_, window)) = self.hierarchy_popup.as_mut().filter(|(id, _)| tree == Some(*id)) {
            for part in &mut window.root.children {
                (part.rect.x, part.rect.y) = (part.rect.x + by.0, part.rect.y + by.1);
            }
        }
    }
}

pub(super) fn is_input(path: &[String]) -> bool {
    has(path, INPUT)
}

pub(super) fn hint(ctx: &Ctx) -> String {
    ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(HINT_TEXT)).unwrap_or_default()
}
