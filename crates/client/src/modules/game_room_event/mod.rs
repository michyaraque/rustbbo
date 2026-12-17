use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const CONTRACTED: i32 = 25;
const HIDDEN: [&str; 9] = [
    "event_bg_owner",
    "event_bg_visitor",
    "modify_link_region",
    "extend_event_region",
    "create_link",
    "in_progress_txt",
    "desc_txt",
    "header_txt",
    "bg_region",
];

#[derive(Default)]
pub struct RoomEvent {
    window: Option<Window>,
}

impl ModuleDef<Client> for RoomEvent {
    const MANIFEST: Manifest =
        Manifest::new("game_room_event").describe("Room event panel under the purse").deps(&["game_room"]).autoload(38).layer(96);
}

impl Module<Client> for RoomEvent {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(window) = self.window.as_mut().filter(|w| w.visible) else { return };
        match *event {
            Event::Hover { x, y } => window.hover(x as i32, y as i32, false),
            Event::Click { x, y } if window.contains(x as i32, y as i32) => log::info!("room event: promotion is not ported yet"),
            _ => {}
        }
        let _ = ctx;
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let can_control = ctx.state.room.as_ref().is_some_and(|r| r.rights.can_control());
        let ui = &boot.content.ui;
        let window = self.window.get_or_insert_with(|| {
            let mut w = Window::new(ui.event_info.root.clone());
            for name in HIDDEN {
                w.show(name, false);
            }
            w.root.rect.h = CONTRACTED;
            w
        });
        let state = &mut *ctx.state;
        if !can_control {
            state.extensions.detach(Extension::RoomEvent);
        }
        window.visible = can_control;
        if !window.visible {
            return;
        }
        state.extensions.attach_before(Extension::RoomEvent, window.root.rect.h, |e| matches!(e, Extension::QuestTracker(_)));
        let Some(top) = state.extensions.top(Extension::RoomEvent) else { return };
        window.origin = (Extensions::left(state.screen.width), top);
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
