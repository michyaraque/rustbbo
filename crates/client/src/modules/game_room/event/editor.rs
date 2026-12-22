use proto::messages::{EditRoomEvent, RoomAdError, RoomEventData};
use ui::window::Window;

use crate::host::{Ctx, Event, Focus, Frame};
use crate::windows::dialog::{Caret, Dialog, named, show_input};
use crate::windows::field_errors::{self, Originals};
use crate::windows::{WindowPainter, autosize, panel, text_width};

const OWNER: &str = "game_room_event";
const VIEW: &str = "iro_event_settings";
const NAME: &str = "event_name";
const DESCRIPTION: &str = "event_desc";
const NAME_LENGTH: &str = "25";
const DESCRIPTION_LENGTH: &str = "100";
const SHORTEST_NAME: usize = 3;
const EDIT_TITLE: &str = "navigator.eventsettings.editcaption";
const CREATE_TITLE: &str = "navigator.createevent";
const NAME_MISSING: &str = "navigator.eventsettings.nameerr";
const FILTERED: &str = "roomad.error.0.description";
const NAME_FILTERED: i32 = 0;
const DESCRIPTION_FILTERED: i32 = 1;

pub struct EventEditor {
    dialog: Dialog,
    name: String,
    description: String,
    focused: Option<&'static str>,
    originals: Originals,
}

fn is_name_valid(name: &str) -> bool {
    name.trim().chars().count() >= SHORTEST_NAME
}

fn limit(window: &mut Window, field: &str, length: &str) {
    if let Some(input) = window.node_mut(field) {
        input.vars.insert("max_chars".into(), length.into());
    }
}

impl EventEditor {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        limit(&mut window, NAME, NAME_LENGTH);
        limit(&mut window, DESCRIPTION, DESCRIPTION_LENGTH);
        window.visible = false;
        let boot = ctx.state.boot.as_ref()?;
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        Some(Self { dialog: Dialog::new(window), name: String::new(), description: String::new(), focused: None, originals: Vec::new() })
    }

    pub fn is_shown(&self) -> bool {
        self.dialog.window.visible
    }

    pub fn show(&mut self, ctx: &mut Ctx, event: Option<&RoomEventData>) {
        self.clear_errors();
        let title = if event.is_some() { EDIT_TITLE } else { CREATE_TITLE };
        let title = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(title)).unwrap_or_else(|| title.to_owned());
        self.dialog.window.root.set_caption(&title);
        (self.name, self.description) = event.map(|event| (event.event_name.clone(), event.event_description.clone())).unwrap_or_default();
        self.dialog.window.visible = true;
        ctx.state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.focused = None;
        ctx.state.focus.take_if(|focus| focus.owner == OWNER);
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    fn clear_errors(&mut self) {
        field_errors::clear(&mut self.dialog.window.root, &mut self.originals);
    }

    fn show_error(&mut self, ctx: &mut Ctx, field: &'static str, key: &str) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let template = &ui.room_settings.error.root;
        let message = boot.gamedata.texts.get(key).unwrap_or_else(|| key.to_owned());
        let mut probe = template.find("error_text").cloned().unwrap_or_default();
        probe.caption.clone_from(&message);
        let width = text_width(ui, &mut ctx.state.text, &probe);
        field_errors::display(&mut self.dialog.window.root, template, field, message, width, &mut self.originals);
        self.dialog.window.arrange();
    }

    pub fn reject(&mut self, ctx: &mut Ctx, error: RoomAdError) {
        self.clear_errors();
        let field = match error.code {
            NAME_FILTERED => NAME,
            DESCRIPTION_FILTERED => DESCRIPTION,
            _ => return,
        };
        self.show_error(ctx, field, FILTERED);
        self.text_mut(field).clone_from(&error.filtered_text);
        if let Some(focus) = ctx.state.focus.as_mut().filter(|focus| focus.is(OWNER, field)) {
            *focus = Focus::new(OWNER, field, error.filtered_text);
        }
    }

    fn text_mut(&mut self, field: &str) -> &mut String {
        if field == NAME { &mut self.name } else { &mut self.description }
    }

    fn save(&mut self, ctx: &mut Ctx, event: Option<&RoomEventData>) {
        let Some(event) = event else { return };
        self.clear_errors();
        if is_name_valid(&self.name) {
            ctx.post(&EditRoomEvent { ad_id: event.ad_id, name: self.name.clone(), description: self.description.clone() });
        } else {
            self.show_error(ctx, NAME, NAME_MISSING);
        }
    }

    pub fn sync(&mut self, ctx: &mut Ctx, event: Option<&RoomEventData>) {
        let Some(field) = self.focused else { return };
        if let Some(focus) = ctx.state.focus.as_ref().filter(|focus| focus.is(OWNER, field)) {
            if focus.text != *self.text_mut(field) {
                self.text_mut(field).clone_from(&focus.text);
            }
            return;
        }
        self.leave(ctx, None, event);
    }

    fn leave(&mut self, ctx: &mut Ctx, next: Option<&'static str>, event: Option<&RoomEventData>) {
        if std::mem::replace(&mut self.focused, next).is_some_and(|left| Some(left) != next) {
            self.save(ctx, event);
        }
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event, edited: Option<&RoomEventData>) {
        if let Event::Submit { focus } = event
            && focus.is(OWNER, DESCRIPTION)
            && let Some(focus) = ctx.state.focus.as_mut()
        {
            focus.insert("\n");
        }
        let Some(path) = self.dialog.handle(&ctx.state.ui, event) else { return };
        if panel::is_close(&path) {
            self.leave(ctx, None, edited);
            return self.hide(ctx);
        }
        if let Some(field) = [NAME, DESCRIPTION].into_iter().find(|field| named(&path, field)) {
            self.leave(ctx, Some(field), edited);
            ctx.state.focus = Some(Focus::new(OWNER, field, self.text_mut(field).as_str()));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.is_shown() {
            return;
        }
        self.dialog.place(ctx);
        let state = &mut *ctx.state;
        for (field, text) in [(NAME, &self.name), (DESCRIPTION, &self.description)] {
            let caret = Caret::of(state.focus.as_ref().filter(|focus| focus.is(OWNER, field)));
            show_input(&mut self.dialog.window, field, text, caret);
        }
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut self.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_needs_three_letters_besides_its_spaces() {
        assert!(is_name_valid("Fun") && is_name_valid("  Café  "));
        assert!(!is_name_valid("") && !is_name_valid("  ab  "));
    }
}
