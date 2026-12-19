use proto::messages::{PermanentVariables, VariableOwnersPage, WiredLogPage, WiredVariable};
use ui::window::Window;

use super::holder::{HolderAction, HolderView, VALUE_INPUT as HOLDER_VALUE};
use super::logs::{self, LogsAction};
use super::owners::OwnersAction;
use super::paged::{Nav, PAGE_INPUT};
use super::preview::{HEAD_ONLY, Subject};
use crate::wired_variables::Listener;
use crate::wired_varpick::{PickerEvent, VariablePicker};
use super::{Env, NAME, WiredMenu};
use crate::dropdown::DropPopup;
use crate::host::{Ctx, Focus, Frame, State};
use crate::notification::{Notification, NotificationStyle};
use crate::windows::WindowPainter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Win {
    Main,
    Logs,
    Owners,
    Holder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Cell,
    Value,
    Picker,
    LogsPage,
    LogsFilter,
    OwnersPage,
    HolderValue,
    HolderPicker,
}

impl Field {
    pub const ALL: [Field; 8] =
        [Self::Cell, Self::Value, Self::Picker, Self::LogsPage, Self::LogsFilter, Self::OwnersPage, Self::HolderValue, Self::HolderPicker];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cell => "cell",
            Self::Value => "value",
            Self::Picker => "picker",
            Self::LogsPage => "logs_page",
            Self::LogsFilter => "logs_filter",
            Self::OwnersPage => "owners_page",
            Self::HolderValue => "holder_value",
            Self::HolderPicker => "holder_picker",
        }
    }

    fn digits_only(self) -> bool {
        matches!(self, Self::LogsPage | Self::OwnersPage)
    }
}

const WHEEL_STEP: i32 = 20;

fn picker_texts<'e>(env: &'e Env<'_, '_>) -> impl Fn(&str) -> String + 'e {
    move |k: &str| env.loc(k)
}

impl WiredMenu {
    pub(super) fn focus(&mut self, ctx: &mut Ctx, field: Field, text: String) {
        ctx.state.focus = Some(Focus::new(NAME, field.name(), text));
        self.field = Some(field);
    }

    pub(super) fn request_room_logs(&mut self, ctx: &mut Ctx) {
        self.logs.user_request();
        let mut env = menu_env!(self, ctx);
        logs::request(&mut env, 1, -1, -1, "");
    }

    pub(super) fn on_logs(&mut self, ctx: &mut Ctx, page: WiredLogPage) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let l = &boot.content.ui.wired_menu;
        let env = menu_env!(self, ctx);
        let screen = env.screen();
        self.logs.on_page(&env, &l.logs.root, &l.table.root, page, screen);
    }

    pub(super) fn on_owners(&mut self, ctx: &mut Ctx, page: VariableOwnersPage) {
        if page.amount != super::owners::PAGE_SIZE {
            return;
        }
        self.pending_owners = Some(page);
        self.request_variables(ctx, vec![(Listener::Owners, true)]);
    }

    pub(super) fn on_holder(&mut self, ctx: &mut Ctx, data: PermanentVariables) {
        self.pending_holder = Some(data);
        self.request_variables(ctx, vec![(Listener::Holder, true)]);
    }

    pub(super) fn on_holder_result(&mut self, ctx: &mut Ctx, success: bool) {
        if !success {
            let text = "${wiredmenu.variable_management_detail.notification.modification_failed}";
            ctx.emit(crate::host::Event::Notify(Notification::new(text, NotificationStyle::Wired)));
        }
    }

    pub(super) fn deliver_secondary(&mut self, ctx: &mut Ctx, listener: Listener, list: &[WiredVariable]) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let l = &boot.content.ui.wired_menu;
        let mut env = menu_env!(self, ctx);
        let screen = env.screen();
        match listener {
            Listener::Owners => {
                let Some(page) = self.pending_owners.take() else { return };
                let Some(variable) = list.iter().find(|v| v.id == page.variable_id).cloned() else { return };
                self.owners.on_page(&env, &l.owners.root, &l.table.root, page, variable, screen);
            }
            Listener::Holder => {
                let Some(data) = self.pending_holder.take() else { return };
                let holder = self.holder.get_or_insert_with(|| HolderView::new(&l.holder.root, &l.table.root, &l.picker.root, &env));
                holder.on_data(&env, data, list, screen);
            }
            Listener::HolderBubble => {
                let room = env.room_id();
                if let Some(h) = self.holder.as_mut() {
                    h.open_bubble(list, room, &env.ctx.state.wired_variable_history);
                    let texts = picker_texts(&env);
                    h.picker.rebuild_popup(&texts);
                }
            }
            _ => {}
        }
        let _ = &mut env;
    }

    fn window(&self, win: Win) -> Option<&Window> {
        match win {
            Win::Main => self.view.as_ref().map(|v| v.window()),
            Win::Logs => self.logs.view.as_ref().map(|v| &v.window),
            Win::Owners => self.owners.view.as_ref().map(|v| &v.window),
            Win::Holder => self.holder.as_ref().map(|v| &v.window),
        }
    }

    fn window_mut(&mut self, win: Win) -> Option<&mut Window> {
        match win {
            Win::Main => self.view.as_mut().map(|v| v.window_mut()),
            Win::Logs => self.logs.view.as_mut().map(|v| &mut v.window),
            Win::Owners => self.owners.view.as_mut().map(|v| &mut v.window),
            Win::Holder => self.holder.as_mut().map(|v| &mut v.window),
        }
    }

    pub(super) fn window_at(&self, frame: &ui::window::Frame, x: i32, y: i32) -> Option<Win> {
        [Win::Holder, Win::Owners, Win::Logs, Win::Main]
            .into_iter()
            .find(|w| self.window(*w).is_some_and(|win| win.visible && win.accepts(frame, x, y)))
    }

    fn picker_mut(&mut self, holder: bool) -> Option<&mut VariablePicker> {
        match holder {
            true => self.holder.as_mut().map(|h| &mut h.picker),
            false => self.view.as_mut().map(|v| v.picker()),
        }
    }

    fn picker_event(&mut self, ctx: &mut Ctx, holder: bool, event: PickerEvent) {
        match (&event, holder) {
            (PickerEvent::Focus(text), true) => self.focus(ctx, Field::HolderPicker, text.clone()),
            (PickerEvent::Focus(text), false) => self.focus(ctx, Field::Picker, text.clone()),
            (PickerEvent::Changed(v), true) => {
                let v = v.clone();
                if let Some(h) = self.holder.as_mut() {
                    h.picker_changed(v.as_ref());
                }
            }
            (PickerEvent::Changed(_), false) => {
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.picker_event(&mut env, &event);
                }
            }
        }
        let env = menu_env!(self, ctx);
        let texts = picker_texts(&env);
        if holder {
            if let Some(h) = self.holder.as_mut() {
                h.picker.rebuild_popup(&texts);
                h.refresh_picker();
            }
        } else if let Some(view) = self.view.as_mut() {
            view.picker().rebuild_popup(&texts);
        }
    }

    pub(super) fn picker_press(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        for holder in [true, false] {
            let Some(p) = self.picker_mut(holder) else { continue };
            if !p.is_expanded() {
                continue;
            }
            if p.contains(x, y) {
                return true;
            }
            if let Some(e) = p.deactivate() {
                self.picker_event(ctx, holder, e);
            } else {
                self.picker_event(ctx, holder, PickerEvent::Focus(String::new()));
                ctx.state.focus = None;
            }
        }
        false
    }

    pub(super) fn picker_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        for holder in [true, false] {
            let env = menu_env!(self, ctx);
            let texts = |k: &str| env.loc(k);
            let picker = match holder {
                true => self.holder.as_mut().map(|h| &mut h.picker),
                false => self.view.as_mut().map(|v| v.picker()),
            };
            let Some(p) = picker.filter(|p| p.contains(x, y)) else { continue };
            let events = p.click_popup(x, y, &texts);
            drop(env);
            for e in events {
                self.picker_event(ctx, holder, e);
            }
            return true;
        }
        false
    }

    pub(super) fn secondary_press(&mut self, ctx: &mut Ctx, win: Win, x: i32, y: i32) {
        if let Some(w) = self.window(win)
            && w.drag_handle(x, y)
        {
            self.drag = Some((win, x - w.origin.0, y - w.origin.1));
        }
        let path = self.window(win).and_then(|w| w.hit(x, y)).unwrap_or_default();
        let env = menu_env!(self, ctx);
        match win {
            Win::Logs => {
                if let Some(v) = self.logs.view.as_mut() {
                    v.table.press_or_away(&path);
                }
            }
            Win::Owners => self.owners.press(&path),
            Win::Holder => {
                if let Some(h) = self.holder.as_mut() {
                    h.press(&env, &path);
                }
            }
            Win::Main => {}
        }
    }

    pub(super) fn secondary_click(&mut self, ctx: &mut Ctx, win: Win, x: i32, y: i32) {
        let Some(path) = self.window(win).and_then(|w| w.hit(x, y)) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        match win {
            Win::Logs => {
                let mut env = menu_env!(self, ctx);
                match self.logs.click(&mut env, &path) {
                    Some(LogsAction::OpenMenu(menu)) => {
                        if let Some(w) = self.logs.view.as_ref() {
                            self.menu = DropPopup::open(&boot.content.ui, &mut env.ctx.state.text, &w.window, menu, env.ctx.state.ui.desktop).map(|p| (Win::Logs, p));
                        }
                    }
                    Some(LogsAction::FocusInput(PAGE_INPUT, text)) => {
                        drop(env);
                        self.focus(ctx, Field::LogsPage, text);
                    }
                    Some(LogsAction::FocusInput(_, text)) => {
                        drop(env);
                        self.focus(ctx, Field::LogsFilter, text);
                    }
                    None => {}
                }
            }
            Win::Owners => {
                let mut env = menu_env!(self, ctx);
                match self.owners.click(&mut env, &path) {
                    Some(OwnersAction::OpenMenu(menu)) => {
                        if let Some(w) = self.owners.view.as_ref() {
                            self.menu = DropPopup::open(&boot.content.ui, &mut env.ctx.state.text, &w.window, menu, env.ctx.state.ui.desktop).map(|p| (Win::Owners, p));
                        }
                    }
                    Some(OwnersAction::FocusInput(text)) => {
                        drop(env);
                        self.focus(ctx, Field::OwnersPage, text);
                    }
                    None => {}
                }
            }
            Win::Holder => {
                let mut env = menu_env!(self, ctx);
                let Some(h) = self.holder.as_mut() else { return };
                let action = h.click(&mut env, &path);
                drop(env);
                match action {
                    Some(HolderAction::NeedVariables) => self.request_variables(ctx, vec![(Listener::HolderBubble, true)]),
                    Some(HolderAction::FocusValue(text)) => self.focus(ctx, Field::HolderValue, text),
                    Some(HolderAction::Picker(e)) => self.picker_event(ctx, true, e),
                    None => {}
                }
            }
            Win::Main => {}
        }
    }

    pub(super) fn menu_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some((win, popup)) = self.menu.take() else { return false };
        if let Some(i) = popup.picked(x, y) {
            let mut env = menu_env!(self, ctx);
            match win {
                Win::Logs => self.logs.picked(&mut env, popup.menu, i),
                Win::Owners => self.owners.picked(&mut env, popup.menu, i),
                Win::Main | Win::Holder => {}
            }
        }
        popup.window.contains(x, y)
    }

    pub(super) fn secondary_hover(&mut self, x: i32, y: i32) {
        if let Some((win, dx, dy)) = self.drag
            && win != Win::Main
            && let Some(w) = self.window_mut(win)
        {
            w.origin = (x - dx, y - dy);
        }
        for win in [Win::Logs, Win::Owners, Win::Holder] {
            if let Some(w) = self.window_mut(win) {
                w.hover(x, y, false);
            }
        }
        if let Some((_, p)) = self.menu.as_mut() {
            p.window.hover(x, y, false);
        }
    }

    pub(super) fn picker_hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        for holder in [true, false] {
            let env = menu_env!(self, ctx);
            let texts = |k: &str| env.loc(k);
            let picker = match holder {
                true => self.holder.as_mut().map(|h| &mut h.picker),
                false => self.view.as_mut().map(|v| v.picker()),
            };
            if let Some(p) = picker
                && p.hover(x, y)
            {
                p.rebuild_popup(&texts);
            }
            if let Some(p) = self.picker_mut(holder).and_then(|p| p.popup.as_mut()) {
                p.hover(x, y, false);
            }
        }
    }

    pub(super) fn secondary_wheel(&mut self, win: Win, x: i32, y: i32, steps: i32) {
        if let Some(w) = self.window_mut(win) {
            w.scroll_at(x, y, -steps * WHEEL_STEP);
        }
    }

    pub(super) fn secondary_double_click(&mut self, ctx: &mut Ctx, win: Win, x: i32, y: i32) {
        let Some(path) = self.window(win).and_then(|w| w.hit(x, y)) else { return };
        let text = match win {
            Win::Logs => self.logs.view.as_mut().and_then(|v| v.table.double_click(&path)),
            Win::Owners => self.owners.view.as_mut().and_then(|v| v.table.double_click(&path)),
            Win::Holder => self.holder.as_mut().and_then(|h| h.table.double_click(&path)),
            Win::Main => None,
        };
        if let Some(text) = text {
            self.editing = Some(win);
            self.focus(ctx, Field::Cell, text);
        }
    }

    pub(super) fn typed(&mut self, ctx: &mut Ctx) {
        let current =
            ctx.state.focus.as_ref().filter(|f| f.owner == NAME).and_then(|f| Field::ALL.iter().copied().find(|x| x.name() == f.field));
        if let Some(field) = self.field.filter(|f| Some(*f) != current) {
            self.field = None;
            self.blurred(ctx, field);
        }
        let Some(field) = current else { return };
        self.field = Some(field);
        if field.digits_only()
            && let Some(f) = ctx.state.focus.as_mut()
            && f.text.chars().any(|c| !c.is_ascii_digit())
        {
            f.text.retain(|c| c.is_ascii_digit());
        }
        let text = ctx.state.focus.as_ref().map(|f| f.text.clone()).unwrap_or_default();
        match field {
            Field::Cell => match self.editing {
                Some(Win::Main) | None => {
                    if let Some(v) = self.view.as_mut() {
                        v.typed(Some(&text));
                    }
                }
                Some(Win::Holder) => {
                    if let Some(h) = self.holder.as_mut() {
                        h.table.type_text(&text);
                    }
                }
                Some(Win::Logs) => {
                    if let Some(v) = self.logs.view.as_mut() {
                        v.table.type_text(&text);
                    }
                }
                Some(Win::Owners) => {
                    if let Some(v) = self.owners.view.as_mut() {
                        v.table.type_text(&text);
                    }
                }
            },
            Field::Value => {
                if let Some(v) = self.view.as_mut() {
                    v.typed_value(&text);
                }
            }
            Field::HolderValue => {
                if let Some(h) = self.holder.as_mut()
                    && h.value != text
                {
                    h.value = text;
                    h.refresh_picker();
                }
            }
            Field::Picker | Field::HolderPicker => {
                let holder = field == Field::HolderPicker;
                if self.picker_mut(holder).is_some_and(|p| p.typed(&text)) {
                    self.picker_event(ctx, holder, PickerEvent::Focus(text));
                }
            }
            Field::LogsPage => self.set_window_caption(Win::Logs, PAGE_INPUT, &text),
            Field::OwnersPage => self.set_window_caption(Win::Owners, PAGE_INPUT, &text),
            Field::LogsFilter => {
                self.logs.filter = text.clone();
                self.set_window_caption(Win::Logs, logs::FILTER_INPUT, &text);
            }
        }
    }

    fn set_window_caption(&mut self, win: Win, name: &str, text: &str) {
        if let Some(w) = self.window_mut(win)
            && w.root.find(name).is_some_and(|n| n.caption != text)
        {
            super::set_caption(&mut w.root, name, text);
            if let Some(n) = w.root.find_mut(name) {
                n.vars.insert("caret".into(), "true".into());
            }
        }
    }

    fn blurred(&mut self, ctx: &mut Ctx, field: Field) {
        let mut env = menu_env!(self, ctx);
        match field {
            Field::Cell => {
                drop(env);
                self.cancel_cell();
            }
            Field::LogsPage => {
                let text = self.logs.view.as_ref().and_then(|v| v.window.root.find(PAGE_INPUT)).map(|n| n.caption.clone());
                self.logs.navigate(&mut env, Nav::PageInput, text.as_deref());
            }
            Field::OwnersPage => {
                let text = self.owners.view.as_ref().and_then(|v| v.window.root.find(PAGE_INPUT)).map(|n| n.caption.clone());
                self.owners.navigate(&mut env, Nav::PageInput, text.as_deref());
            }
            _ => {}
        }
        for win in [Win::Logs, Win::Owners, Win::Holder, Win::Main] {
            if let Some(w) = self.window_mut(win) {
                for name in [PAGE_INPUT, logs::FILTER_INPUT, HOLDER_VALUE, super::inspection::VALUE_INPUT] {
                    if let Some(n) = w.root.find_mut(name) {
                        n.vars.remove("caret");
                    }
                }
            }
        }
    }

    pub(super) fn cancel_cell(&mut self) {
        match self.editing.take() {
            Some(Win::Holder) => {
                if let Some(h) = self.holder.as_mut() {
                    h.table.cancel_edit();
                }
            }
            Some(Win::Logs) => {
                if let Some(v) = self.logs.view.as_mut() {
                    v.table.cancel_edit();
                }
            }
            Some(Win::Owners) => {
                if let Some(v) = self.owners.view.as_mut() {
                    v.table.cancel_edit();
                }
            }
            Some(Win::Main) | None => {
                if let Some(v) = self.view.as_mut() {
                    v.cancel_cell();
                }
            }
        }
    }

    pub(super) fn submit(&mut self, ctx: &mut Ctx, field: Field, text: &str) {
        match field {
            Field::Cell => {
                let mut env = menu_env!(self, ctx);
                match self.editing.take() {
                    Some(Win::Holder) => {
                        if let Some(h) = self.holder.as_mut() {
                            h.table.type_text(text);
                            if let Some(super::table::TableEvent::Edit { row, column, value }) = h.table.submit() {
                                h.edit(&mut env, row, column, &value);
                            }
                        }
                    }
                    Some(Win::Logs) | Some(Win::Owners) => {
                        drop(env);
                        self.cancel_cell();
                    }
                    Some(Win::Main) | None => {
                        if let Some(view) = self.view.as_mut() {
                            view.submit_cell(&mut env, text);
                        }
                    }
                }
                ctx.state.focus = None;
                self.field = None;
            }
            Field::LogsPage => {
                let mut env = menu_env!(self, ctx);
                self.logs.navigate(&mut env, Nav::PageInput, Some(text));
            }
            Field::OwnersPage => {
                let mut env = menu_env!(self, ctx);
                self.owners.navigate(&mut env, Nav::PageInput, Some(text));
            }
            Field::LogsFilter => {
                self.logs.filter = text.to_string();
                let mut env = menu_env!(self, ctx);
                self.logs.update_filters(&mut env);
            }
            Field::Picker | Field::HolderPicker => {
                let holder = field == Field::HolderPicker;
                if let Some(e) = self.picker_mut(holder).and_then(VariablePicker::enter) {
                    self.picker_event(ctx, holder, e);
                }
            }
            Field::Value | Field::HolderValue => {}
        }
    }

    pub(super) fn cancel(&mut self, ctx: &mut Ctx, field: Field) {
        match field {
            Field::Cell => {
                self.cancel_cell();
                ctx.state.focus = None;
                self.field = None;
            }
            Field::Picker | Field::HolderPicker => {
                let holder = field == Field::HolderPicker;
                if let Some(p) = self.picker_mut(holder) {
                    p.escape();
                }
                self.picker_event(ctx, holder, PickerEvent::Focus(String::new()));
                ctx.state.focus = None;
                self.field = None;
            }
            _ => {}
        }
    }

    pub(super) fn secondary_update(&mut self, ctx: &mut Ctx) {
        let mut env = menu_env!(self, ctx);
        self.logs.update(&mut env);
    }

    pub(super) fn secondary_draw(&mut self, ui: &crate::content::UiContent, state: &mut State, frame: &mut Frame, now: f64) {
        if let Some(v) = self.logs.view.as_mut().filter(|v| v.is_showing()) {
            v.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut v.relayout) {
                crate::windows::autosize(&mut v.window, ui, &mut state.text);
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut v.window, &mut state.ui);
        }
        if let Some(v) = self.owners.view.as_mut().filter(|v| v.is_showing()) {
            v.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut v.relayout) {
                crate::windows::autosize(&mut v.window, ui, &mut state.text);
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut v.window, &mut state.ui);
        }
        if let Some(h) = self.holder.as_mut().filter(|h| h.is_showing()) {
            h.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut h.relayout) {
                crate::windows::autosize(&mut h.window, ui, &mut state.text);
            }
            let center = [47.0, 47.0];
            let figure = h.preview().map(|(pet, f)| (pet, f.to_string()));
            match figure {
                Some((true, f)) => self.holder_preview.render(state, Subject::Pet(&f), center),
                Some((false, f)) => self.holder_preview.render(state, Subject::Avatar(&f, HEAD_ONLY), center),
                None => self.holder_preview.quads.clear(),
            }
            let slots = [(super::view::PREVIEW_SLOT, self.holder_preview.quads.as_slice())];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut h.window, &mut state.ui);
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for holder in [true, false] {
            let popup = match holder {
                true => self.holder.as_mut().and_then(|h| h.picker.popup.as_mut()),
                false => self.view.as_mut().and_then(|v| v.picker().popup.as_mut()),
            };
            if let Some(p) = popup {
                painter.window(p, &mut state.ui);
            }
        }
        if let Some((_, p)) = self.menu.as_mut() {
            painter.window(&mut p.window, &mut state.ui);
        }
    }
}

pub(super) fn focus_of(f: &Focus) -> Option<Field> {
    (f.owner == NAME).then(|| Field::ALL.iter().copied().find(|x| x.name() == f.field)).flatten()
}
