use ui::skin::Rect;

use super::NAME;
use crate::habbicons::OPEN_LINK;
use crate::habbicons::picker::{MAX_QUERY, Picker, PickerClick, PickerStyle};
use crate::host::{Ctx, Event, Focus, Frame};

pub const SEARCH_FIELD: &str = "habbicon_search";
const MARGIN: i32 = 4;
const STYLE: PickerStyle = PickerStyle {
    columns: 5,
    slot: 45,
    spacing: 2,
    min_height: 94,
    max_height: 304,
    top_bar: 42,
    bottom_padding: 6,
    filled: 4294967295,
    empty: 4292730333,
    hover: 4293848814,
    blends: Some((0.85, 0.4)),
    colored_fallback: false,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnseenMarks {
    Keep,
    Reset,
}

#[derive(Default)]
pub struct MessengerPicker {
    picker: Option<Picker>,
    raised: bool,
}

impl MessengerPicker {
    fn shown(&self) -> Option<&Picker> {
        self.picker.as_ref().filter(|p| p.visible())
    }

    fn shown_mut(&mut self) -> Option<&mut Picker> {
        self.picker.as_mut().filter(|p| p.visible())
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.shown().is_some_and(|p| p.contains(x, y))
    }

    pub fn toggle(&mut self, ctx: &mut Ctx) {
        if self.shown().is_some() {
            self.hide(ctx, UnseenMarks::Reset);
            return;
        }
        if self.picker.is_none() {
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            let ui = &boot.content.ui;
            self.picker = Some(Picker::new(&ui.habbicons.picker, &ui.unseen_counter.root, STYLE));
        }
        let Some(picker) = self.picker.as_mut() else { return };
        picker.show();
        ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, picker.query()));
        self.raised = false;
    }

    pub fn hide(&mut self, ctx: &mut Ctx, marks: UnseenMarks) {
        let Some(picker) = self.shown_mut() else { return };
        picker.hide(&mut ctx.state.habbicons, marks == UnseenMarks::Reset);
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, SEARCH_FIELD)) {
            ctx.state.focus = None;
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Option<i32> {
        let picker = self.shown_mut()?;
        match picker.window.hit(x, y).and_then(|path| picker.classify(&path))? {
            PickerClick::Habbicon(id) => {
                ctx.state.habbicons.store.remove_unseen(id);
                if ctx.state.modifiers.shift {
                    picker.clear_unseen(id);
                } else {
                    self.hide(ctx, UnseenMarks::Keep);
                }
                return Some(id);
            }
            PickerClick::OpenHub => {
                ctx.state.habbicons.store.reset_unseen();
                ctx.emit(Event::ClientLink(OPEN_LINK.into()));
                self.hide(ctx, UnseenMarks::Keep);
            }
            PickerClick::Clear => {
                picker.set_query("");
                ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, ""));
            }
            PickerClick::Search => ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, picker.query())),
        }
        None
    }

    pub fn cancel(&mut self, ctx: &mut Ctx) {
        if let Some(picker) = self.shown_mut().filter(|p| !p.query().is_empty()) {
            picker.set_query("");
            ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, ""));
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(picker) = self.shown_mut() {
            picker.hover(x, y);
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) -> bool {
        let Some(picker) = self.shown_mut().filter(|p| p.contains(x, y)) else { return false };
        picker.wheel(x, y, steps);
        true
    }

    pub fn raise(&mut self) {
        self.raised = false;
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, button: Option<Rect>, input: Option<Rect>) {
        let (Some(boot), Some(picker)) = (ctx.state.boot.clone(), self.picker.as_mut().filter(|p| p.visible())) else { return };
        let state = &mut *ctx.state;
        let focus = state.focus.as_mut().filter(|f| f.is(NAME, SEARCH_FIELD));
        let focused = focus.is_some();
        if let Some(focus) = focus {
            if focus.text.chars().count() > MAX_QUERY {
                focus.text = focus.text.chars().take(MAX_QUERY).collect();
            }
            picker.set_query(&focus.text);
        }
        picker.refresh(&state.habbicons, &|key: &str| boot.gamedata.texts.get(key));
        picker.set_input(focused);
        if let (Some(button), Some(input)) = (button, input) {
            let root = picker.window.root.rect;
            picker.window.origin = (button.x - root.x, input.y - root.h - MARGIN - root.y);
        }
        picker.draw(&boot.content.ui, state, &mut frame.overlay);
        if !std::mem::replace(&mut self.raised, true) {
            state.ui.activate(picker.window.id());
        }
    }
}
