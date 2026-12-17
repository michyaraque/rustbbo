use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const COLUMN_WIDTH: i32 = 192;
const MARGIN: i32 = 3;
const PURSE_TOP: i32 = -5;
const PURSE_HEIGHT: i32 = 77;
const SPACING: i32 = 2;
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
        window.visible = can_control;
        if !window.visible {
            return;
        }
        let state = &mut *ctx.state;
        window.origin = (state.screen.width as i32 - COLUMN_WIDTH - MARGIN, PURSE_TOP + PURSE_HEIGHT + SPACING + state.hud.room_group_info);
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
