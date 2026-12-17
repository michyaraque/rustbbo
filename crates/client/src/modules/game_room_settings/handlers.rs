use proto::messages::{RoomSettingsData, RoomSettingsSaveError};

use super::control::{center, text};
use super::form::SettingsForm;
use super::save::{Field, Tab};
use super::settings::{self, Editor, UserLists};
use super::users::{self, UserList};
use super::{Focused, NAME, RoomSettings};
use crate::host::Ctx;

const FRIENDS_LABEL_KEY: &str = "roomsettings.access_rights.friends";
const FRIENDS_LABEL: &str = "Friends Only";
const EMPLOYEE: i32 = 4;

impl RoomSettings {
    pub(super) fn on_settings(&mut self, ctx: &mut Ctx, data: RoomSettingsData) {
        if data.room_id != self.flat_id {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let me = ctx.state.me.as_ref();
        let (vip, employee) = (me.is_some_and(|m| m.has_vip()), me.is_some_and(|m| m.security_level >= EMPLOYEE));
        let created = self.editor.is_none();
        match self.editor.as_mut() {
            Some(editor) => {
                editor.form.data = data;
                editor.lists = UserLists::default();
            }
            None => {
                let label = boot.gamedata.texts.get(FRIENDS_LABEL_KEY).unwrap_or_else(|| FRIENDS_LABEL.to_string());
                let form = SettingsForm::new(&boot.content.ui.room_settings.window.root, data, &self.nav, label);
                self.editor = Some(Editor::new(form));
            }
        }
        self.refresh_settings(ctx);
        let texts = &boot.gamedata.texts;
        let localize = |raw: &str| ui::layout::localize(raw, |k| texts.get(k));
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        let Some(editor) = self.editor.as_mut() else { return };
        editor.form.populate(&self.nav, vip, employee, &localize);
        editor.clear_errors();
        crate::windows::autosize(&mut editor.form.window, &boot.content.ui, &mut ctx.state.text);
        editor.form.place_remove_icon();
        if created {
            center(&mut editor.form.window, screen);
        }
    }

    pub(super) fn on_save_error(&mut self, ctx: &mut Ctx, error: RoomSettingsSaveError) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(editor) = self.editor.as_mut().filter(|e| error.room_id == self.flat_id && e.saved_flat >= 1) else { return };
        editor.saved_flat = 0;
        let tags = [editor.form.texts[Field::Tag1 as usize].clone(), editor.form.texts[Field::Tag2 as usize].clone()];
        let autokick = editor.form.values().autokick_message();
        let marks = settings::save_error_field(error.code, &error.info, [&tags[0], &tags[1]]);
        let tab = marks.first().map_or(Tab::Basic, |m| m.0);
        editor.form.switch_to(tab);
        for (_, field, message) in marks {
            let message = if message.is_empty() { autokick.to_string() } else { message };
            let message = text(ctx, &message);
            self.show_error(ctx, &boot.content.ui, field, message);
        }
        self.refresh_settings(ctx);
    }

    pub(super) fn on_controllers(&mut self, ctx: &mut Ctx, flat: i32, change: impl FnOnce(&mut UserLists)) {
        let Some(editor) = self.editor.as_mut().filter(|_| flat == self.flat_id) else { return };
        change(&mut editor.lists);
        if editor.form.tab == Tab::RoomRights {
            self.refresh_settings(ctx);
        }
    }

    pub(super) fn on_banned(&mut self, ctx: &mut Ctx, flat: i32, change: impl FnOnce(&mut UserLists)) {
        let Some(editor) = self.editor.as_mut().filter(|_| flat == self.flat_id) else { return };
        change(&mut editor.lists);
        if editor.form.tab == Tab::Moderation {
            self.refresh_settings(ctx);
        }
    }

    pub(super) fn track_focus(&mut self, ctx: &mut Ctx) {
        let Some(focused) = self.focused else { return };
        let still = ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, focused.input()));
        if still {
            return;
        }
        self.focused = None;
        if let Focused::Field(_) = focused {
            self.save(ctx);
        }
    }

    pub(super) fn show_typing(&mut self, ctx: &mut Ctx) {
        let Some(editor) = self.editor.as_mut() else { return };
        let typed = self.focused.zip(ctx.state.focus.as_mut()).filter(|(f, focus)| focus.is(NAME, f.input()));
        let current = typed.as_ref().map(|(f, focus)| (*f, focus.text.as_str()));
        if self.typed.as_ref().map(|(f, t)| (*f, t.as_str())) == current && !editor.dirty {
            return;
        }
        self.typed = current.map(|(f, t)| (f, t.to_string()));
        editor.dirty = false;
        match typed {
            Some((Focused::Field(field), focus)) => {
                let accepted = field.accept(&focus.text);
                if accepted != focus.text {
                    focus.text = accepted.clone();
                }
                editor.form.show_typing(Some((field, &accepted)));
            }
            Some((Focused::Filter, focus)) => {
                editor.form.show_typing(None);
                let changed = editor.lists.filter != focus.text;
                editor.lists.filter = focus.text.clone();
                set_filter_caption(editor, true);
                if changed {
                    self.refresh_settings(ctx);
                }
            }
            None => {
                editor.form.show_typing(None);
                set_filter_caption(editor, false);
            }
        }
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let frame = &ctx.state.ui;
        let windows =
            [self.confirm.as_ref().map(|c| &c.window), self.editor.as_ref().map(|e| &e.form.window), self.info.as_ref().map(|i| &i.window)];
        if let Some(window) = windows.into_iter().flatten().find(|w| w.accepts(frame, x, y) && w.drag_handle(x, y)) {
            self.drag = Some((window.id(), x - window.origin.0, y - window.origin.1));
        }
    }

    pub(super) fn hover(&mut self, x: i32, y: i32) {
        if let Some((id, dx, dy)) = self.drag {
            for window in self.windows_mut().filter(|w| w.id() == id) {
                window.origin = (x - dx, y - dy);
            }
        }
        for window in self.windows_mut() {
            window.hover(x, y, false);
        }
        let Some(editor) = self.editor.as_mut() else { return };
        let path = editor.form.window.hit(x, y).unwrap_or_default();
        for list in UserList::ALL {
            let row = users::row_at(&path).filter(|_| path.iter().any(|n| n == list.list()));
            editor.lists.hover(&mut editor.form.window, list, row);
        }
    }
}

fn set_filter_caption(editor: &mut Editor, focused: bool) {
    let caption = editor.lists.filter.clone();
    if let Some(input) = editor.form.window.node_mut(settings::FILTER) {
        input.caption = caption;
        input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
    }
}
