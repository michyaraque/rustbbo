mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::{Context, Window};

use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::windows::dialog::{Caret, Dialog, named, show_input};
use crate::windows::{WindowPainter, autosize, panel};

const NAME: &str = "game_navigator_password";
const VIEW: &str = "password_input";
const FIELD: &str = "password_input";
const INFO: &str = "info";
const ASK: &str = "navigator.password.info";
const ASK_AGAIN: &str = "navigator.password.retryinfo";
const WRONG_PASSWORD: i32 = -100_002;

struct Room {
    id: i32,
    name: String,
}

#[derive(Default)]
pub struct RoomPassword {
    dialog: Option<Dialog>,
    room: Option<Room>,
    typed: String,
}

impl ModuleDef<Client> for RoomPassword {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Password of a locked room")
        .deps(&["game_navigator"])
        .autoload(41)
        .layer(111)
        .packets(&["GenericError"]);
}

fn open(ctx: &mut Ctx) -> Option<Dialog> {
    let window = Window::new(ctx.state.instantiate(VIEW)?).in_context(Context::Popups);
    let origin = window.origin;
    Some(Dialog::at(window, origin, &mut ctx.state.ui))
}

impl RoomPassword {
    fn show(&mut self, ctx: &mut Ctx, info: &str) {
        let Some(room) = self.room.as_ref() else { return };
        if self.dialog.is_none() {
            self.dialog = open(ctx);
        }
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        self.typed.clear();
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        dialog.window.visible = true;
        dialog.window.caption("room_name", room.name.as_str());
        dialog.window.caption(INFO, boot.gamedata.texts.get(info).unwrap_or_default());
        autosize(&mut dialog.window, &boot.content.ui, &mut ctx.state.text);
        ctx.state.ui.activate(dialog.window.id());
    }

    fn enter(&mut self, ctx: &mut Ctx) {
        let (Some(dialog), Some(room)) = (self.dialog.as_mut(), self.room.as_ref()) else { return };
        dialog.window.visible = false;
        dialog.release();
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        super::open_locked_room(ctx, room.id, &self.typed);
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.dialog = None;
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
    }
}

impl Module<Client> for RoomPassword {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if r.int() == Ok(WRONG_PASSWORD) {
            self.show(ctx, ASK_AGAIN);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomPasswordRequested { room_id, room_name } = event {
            self.room = Some(Room { id: *room_id, name: room_name.clone() });
            return self.show(ctx, ASK);
        }
        let Some(dialog) = self.dialog.as_mut().filter(|dialog| dialog.window.visible) else { return };
        let Some(path) = dialog.handle(&ctx.state.ui, event) else { return };
        if named(&path, "try") {
            self.enter(ctx);
        } else if named(&path, "cancel_region") || panel::is_close(&path) {
            self.close(ctx);
        } else if named(&path, FIELD) {
            ctx.state.focus = Some(Focus::new(NAME, FIELD, self.typed.as_str()));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(dialog) = self.dialog.as_mut().filter(|dialog| dialog.window.visible) else { return };
        let state = &mut *ctx.state;
        let focus = state.focus.as_ref().filter(|focus| focus.is(NAME, FIELD));
        if let Some(focus) = focus.filter(|focus| focus.text != self.typed) {
            self.typed.clone_from(&focus.text);
        }
        show_input(&mut dialog.window, FIELD, &self.typed, Caret::of(focus));
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut dialog.window, &mut state.ui);
    }
}
