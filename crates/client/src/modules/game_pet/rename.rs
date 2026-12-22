use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PetRequestResult, RenamePet};
use proto::wire::Reader;
use ui::skin::State as Look;

use super::PetRequest;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dialog::{Caret, Dialog, named, show_input};

const NAME: &str = "game_pet_rename";
const INPUT: &str = "name_input";
const SAVE: &str = "save_button";
const CANCEL: &str = "cancel_button";
const TITLE_KEY: &str = "infostand.pet.rename.title";
const TITLE: &str = "Rename pet";
const LABEL_KEY: &str = "infostand.pet.rename.name";
const LABEL: &str = "New name";
const REJECTED_KEY: &str = "infostand.pet.rename.rejected";
const REJECTED: &str = "That pet name could not be saved.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Naming,
    Sent,
}

struct Renaming {
    pet_id: i32,
    name: String,
    typed: String,
    request: Request,
    dialog: Dialog,
}

impl Renaming {
    fn new_name(&self) -> Option<&str> {
        let typed = self.typed.trim();
        (self.request == Request::Naming && !typed.is_empty() && typed != self.name).then_some(typed)
    }

    fn show_typed(&mut self, caret: Caret) {
        let enabled = self.new_name().is_some();
        let window = &mut self.dialog.window;
        show_input(window, INPUT, &self.typed, caret);
        if let Some(save) = window.node_mut(SAVE)
            && (save.state == Look::Disabled) == enabled
        {
            save.state = if enabled { Look::Default } else { Look::Disabled };
        }
    }
}

#[derive(Default)]
pub struct PetRename {
    open: Option<Renaming>,
}

impl ModuleDef<Client> for PetRename {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Renaming an own pet from its info stand")
        .deps(&["game_infostand"])
        .packets(&["RenamePetResult"])
        .autoload(44)
        .layer(95);
}

fn text(state: &State, key: &str, default: &str) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| default.to_string())
}

fn is_focused(state: &State) -> bool {
    state.focus.as_ref().is_some_and(|focus| focus.is(NAME, INPUT))
}

impl PetRename {
    fn show(&mut self, ctx: &mut Ctx, pet_id: i32, name: &str) {
        if self.open.is_some() {
            return;
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let mut window = ui::window::Window::new(boot.content.ui.pets.bot_skills.name.root.clone());
        window.caption("configuration_title", text(state, TITLE_KEY, TITLE));
        window.caption("configuration_label", text(state, LABEL_KEY, LABEL));
        crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        state.focus = Some(Focus::tabbed(NAME, INPUT, name));
        let dialog = Dialog::new(window);
        self.open = Some(Renaming { pet_id, name: name.into(), typed: name.into(), request: Request::Naming, dialog });
    }

    fn close(&mut self, state: &mut State) {
        self.open = None;
        if is_focused(state) {
            state.focus = None;
        }
    }

    fn submit(&mut self, ctx: &mut Ctx) {
        let Some(open) = self.open.as_mut() else { return };
        let Some(name) = open.new_name().map(str::to_string) else { return };
        ctx.post(&RenamePet { pet_id: open.pet_id, name });
        open.request = Request::Sent;
    }

    fn cancel(&mut self, state: &mut State) {
        if self.open.as_ref().is_some_and(|open| open.request == Request::Naming) {
            self.close(state);
        }
    }

    fn answered(&mut self, ctx: &mut Ctx, result: PetRequestResult) {
        let Some(open) = self.open.as_mut().filter(|open| open.request == Request::Sent && open.pet_id == result.pet_id) else { return };
        if result.success {
            self.close(ctx.state);
            return ctx.emit(Event::Pet(PetRequest::Renamed { pet_id: result.pet_id }));
        }
        open.request = Request::Naming;
        open.typed.clone_from(&open.name);
        if is_focused(ctx.state) {
            ctx.state.focus = Some(Focus::new(NAME, INPUT, open.name.clone()));
        }
        let (title, summary) = (text(ctx.state, TITLE_KEY, TITLE), text(ctx.state, REJECTED_KEY, REJECTED));
        ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
    }

    fn click(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.open.as_mut() else { return };
        let Some(path) = open.dialog.handle(&ctx.state.ui, event) else { return };
        if named(&path, SAVE) {
            self.submit(ctx);
        } else if named(&path, CANCEL) {
            self.cancel(ctx.state);
        } else if named(&path, INPUT) && !is_focused(ctx.state) {
            ctx.state.focus = Some(Focus::new(NAME, INPUT, open.typed.clone()));
        }
    }
}

impl Module<Client> for PetRename {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match PetRequestResult::parse(r) {
            Ok(result) => self.answered(ctx, result),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Pet(PetRequest::Rename { pet_id, name }) => self.show(ctx, *pet_id, name),
            Event::Pet(PetRequest::CancelRename) | Event::RoomEntered { .. } | Event::RoomLeft => self.close(ctx.state),
            Event::Submit { focus } if focus.is(NAME, INPUT) => self.submit(ctx),
            Event::Cancel { focus } if focus.is(NAME, INPUT) => self.cancel(ctx.state),
            _ => self.click(ctx, event),
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(open) = self.open.as_mut() else { return };
        open.dialog.place(ctx);
        let state = &mut *ctx.state;
        let focus = state.focus.as_ref().filter(|focus| focus.is(NAME, INPUT));
        if let Some(focus) = focus
            && focus.text != open.typed
        {
            open.typed.clone_from(&focus.text);
        }
        open.show_typed(Caret::of(focus));
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;
    use ui::window::Window;

    use super::*;

    fn renaming(typed: &str, request: Request) -> Renaming {
        let dialog = Dialog::new(Window::new(Node::default()));
        Renaming { pet_id: 1, name: "Biscuit".into(), typed: typed.into(), request, dialog }
    }

    #[test]
    fn only_a_different_name_can_be_saved_and_only_once() {
        assert_eq!(renaming("  Pepper ", Request::Naming).new_name(), Some("Pepper"));
        assert_eq!(renaming("Biscuit ", Request::Naming).new_name(), None);
        assert_eq!(renaming("   ", Request::Naming).new_name(), None);
        assert_eq!(renaming("Pepper", Request::Sent).new_name(), None);
    }
}
