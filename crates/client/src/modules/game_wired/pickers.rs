use super::form::{Control, ControlId, Form};
use super::hit::Hit;
use super::{NAME, Wired};
use crate::host::{Ctx, Focus};
use crate::modules::game_wired::varpick::{PickerEvent, VariablePicker};

pub(super) const SEARCH: &str = "search";

fn picker(form: &mut Form, id: ControlId) -> Option<&mut VariablePicker> {
    match form.control_mut(id)? {
        Control::Variable(p) => Some(p),
        Control::Value(v) => Some(&mut v.picker),
        _ => None,
    }
}

fn texts(ctx: &Ctx) -> impl Fn(&str) -> String + use<> {
    let boot = ctx.state.boot.clone();
    move |k: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(k)).unwrap_or_default()
}

impl Wired {
    pub(super) fn popup_picker(&mut self) -> Option<&mut VariablePicker> {
        let id = self.popup?;
        picker(&mut self.editor.as_mut()?.form, id)
    }

    pub(super) fn open_picker(&mut self, ctx: &mut Ctx, id: ControlId, below: bool) {
        let name = if below { Hit::anchor(id) } else { Hit::Picker(id).name() };
        let Some(anchor) = self.window_with(&name).and_then(|w| w.rect_of(&name)) else { return };
        if self.popup.is_some_and(|open| open != id) {
            self.hide_picker(ctx);
        }
        let texts = texts(ctx);
        let room = ctx.state.room.as_ref().map_or(0, |r| r.room_id);
        let Some(p) = self.editor.as_mut().and_then(|e| picker(&mut e.form, id)) else { return };
        if below && p.is_expanded() {
            self.hide_picker(ctx);
            return;
        }
        p.set_history(room, &ctx.state.wired_variable_history);
        p.set_width(anchor.w);
        let event = if below { p.expand_below(anchor, &texts) } else { p.expand(anchor, &texts) };
        self.popup = Some(id);
        self.picker_event(ctx, id, event);
    }

    pub(super) fn hide_picker(&mut self, ctx: &mut Ctx) {
        if let Some(p) = self.popup_picker() {
            p.escape();
        }
        self.popup = None;
        self.end_search(ctx);
        self.dirty = true;
    }

    fn end_search(&mut self, ctx: &mut Ctx) {
        if self.searching.take().is_some() && ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, SEARCH)) {
            ctx.state.focus = None;
        }
    }

    pub(super) fn picker_event(&mut self, ctx: &mut Ctx, id: ControlId, event: PickerEvent) {
        match event {
            PickerEvent::Focus(text) => {
                ctx.state.focus = Some(Focus::new(NAME, SEARCH, text));
                self.searching = Some(id);
                self.focused = None;
            }
            PickerEvent::Changed(variable) => {
                let Some(editor) = self.editor.as_mut() else { return };
                if let Some(value) = editor.form.value_mut(id) {
                    let picked = variable.is_some();
                    value.picked(variable, true);
                    if picked {
                        value.picker.escape();
                    }
                }
                let request = editor.element.changed(&mut editor.form, Some(id));
                self.requests.push(request);
            }
        }
        let texts = texts(ctx);
        match self.editor.as_mut().and_then(|e| picker(&mut e.form, id)) {
            Some(p) if p.is_expanded() => p.rebuild_popup(&texts),
            _ => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
                if self.searching == Some(id) {
                    self.end_search(ctx);
                }
            }
        }
        self.dirty = true;
    }

    pub(super) fn picker_press(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(id) = self.popup else { return false };
        if self.popup_picker().is_some_and(|p| p.contains(x, y)) {
            return true;
        }
        let on_anchor = self.window_with(&Hit::anchor(id)).and_then(|w| w.rect_of(&Hit::anchor(id))).is_some_and(|r| r.contains(x, y));
        if on_anchor {
            return false;
        }
        let event = self.popup_picker().and_then(VariablePicker::deactivate);
        self.popup = None;
        match event {
            Some(event) => self.picker_event(ctx, id, event),
            None => {
                self.end_search(ctx);
                self.dirty = true;
            }
        }
        false
    }

    fn header_hit(&mut self, x: i32, y: i32) -> Option<Hit> {
        let p = self.popup_picker()?;
        let path = p.popup.as_ref()?.hit(x, y)?;
        Hit::from_path(&path)
    }

    pub(super) fn hovered_popup_picks(&mut self, x: i32, y: i32) -> Option<ControlId> {
        match self.header_hit(x, y) {
            Some(Hit::Picks(id)) => Some(id),
            _ => None,
        }
    }

    pub(super) fn picker_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(id) = self.popup else { return false };
        if !self.popup_picker().is_some_and(|p| p.contains(x, y)) {
            return false;
        }
        if let Some(hit @ (Hit::Source(owner, _) | Hit::Check(owner, _))) = self.header_hit(x, y)
            && owner == id
        {
            let Some(editor) = self.editor.as_mut() else { return true };
            let changed = match (editor.form.value_mut(id), hit) {
                (Some(v), Hit::Source(_, target)) => v.popup_target(target),
                (Some(v), _) => {
                    v.toggle_same_holder();
                    true
                }
                (None, _) => false,
            };
            if changed {
                let request = editor.element.changed(&mut editor.form, Some(id));
                self.requests.push(request);
            }
            self.dirty = true;
            return true;
        }
        if let Some(hit @ (Hit::Left(owner) | Hit::Right(owner))) = self.header_hit(x, y)
            && owner == id
        {
            if let Some(editor) = self.editor.as_mut().filter(|e| e.form.value(id).is_some_and(|v| !v.reference_on_target())) {
                editor.step_source(id, matches!(hit, Hit::Right(_)));
                self.dirty = true;
            }
            return true;
        }
        if self.header_hit(x, y) == Some(Hit::Picks(id)) {
            self.pick_furni_list(id);
            return true;
        }
        let texts = texts(ctx);
        let Some(p) = self.popup_picker() else { return false };
        let events = p.click_popup(x, y, &texts);
        for event in events {
            self.picker_event(ctx, id, event);
        }
        true
    }

    pub(super) fn picker_hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let over = match self.header_hit(x, y) {
            Some(Hit::Source(_, target)) => Some(target),
            _ => None,
        };
        if let Some(v) = self.popup.and_then(|id| self.editor.as_mut()?.form.value_mut(id))
            && v.targets.hovered != over
        {
            v.targets.hovered = over;
            self.dirty = true;
        }
        let texts = texts(ctx);
        let Some(p) = self.popup_picker() else { return };
        if p.hover(x, y) {
            p.rebuild_popup(&texts);
        }
        if let Some(w) = p.popup.as_mut() {
            w.hover(x, y, false);
        }
    }

    pub(super) fn searched(&mut self, ctx: &mut Ctx, text: &str) {
        let Some(id) = self.searching else { return };
        let texts = texts(ctx);
        let Some(p) = self.editor.as_mut().and_then(|e| picker(&mut e.form, id)) else { return };
        if p.typed(text) {
            p.rebuild_popup(&texts);
            self.dirty = true;
        }
    }

    pub(super) fn search_submitted(&mut self, ctx: &mut Ctx) {
        let Some(id) = self.searching else { return };
        let event = self.editor.as_mut().and_then(|e| picker(&mut e.form, id)).and_then(VariablePicker::enter);
        if let Some(event) = event {
            self.picker_event(ctx, id, event);
        }
    }
}
