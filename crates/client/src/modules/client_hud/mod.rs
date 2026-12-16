use framework::{Manifest, Module, ModuleDef};
use render::Quad;
use ui::layout::Node;

use crate::engine::text::{FontFace, Style};
use crate::host::{Client, Ctx, Frame, HudLayout, Link};

const STATUS: Style = Style::new(FontFace::Volter, 9, 0xFFFFFF);
const CHAT_WIDTH: i32 = 471;
const CHAT_HEIGHT: i32 = 100;
const INPUT_TOP: i32 = 60;
const HIDDEN: [&str; 2] = ["chatstyles_menu", "habbicon_menu"];
const GAP: i32 = 12;
const MIN_ROOM: i32 = 100;
const BOTTOM_DOCKED: i32 = 104;
const BOTTOM_RAISED: i32 = 160;

fn chat_origin(width: i32, height: i32, hud: HudLayout) -> (i32, i32) {
    let (area, friends) = (hud.toolbar_area, hud.friend_bar);
    let centered = width / 2 - CHAT_WIDTH / 2;
    if width - area - friends > CHAT_WIDTH + GAP && centered >= area + GAP + MIN_ROOM && centered + CHAT_WIDTH <= width - friends {
        (centered, height - BOTTOM_DOCKED)
    } else {
        (centered.max(hud.room_tools_right + GAP), height - BOTTOM_RAISED)
    }
}

#[derive(Default)]
pub struct Hud {
    chat_input: Option<Node>,
    placeholder: String,
}

impl ModuleDef<Client> for Hud {
    const MANIFEST: Manifest = Manifest::new("client_hud").describe("Status line and the room chat input window").autoload(20).layer(100);
}

impl Hud {
    fn status(state: &mut crate::host::State, frame: &mut Frame) {
        let white = state.screen.white;
        let link = match state.net.link {
            Link::Offline => "offline",
            Link::Connecting => "connecting",
            Link::Handshaking => "handshake",
            Link::Online => "online",
        };
        let room = state.room.as_ref().map_or(String::from("no room"), |r| format!("room {} ({})", r.room_id, r.model));
        let s = state.stats;
        let status = format!(
            "Rustbbo  {link}  {room}  {:.0} fps  {} quads  {} draws  atlas {} KiB/{} pages",
            s.fps,
            s.quads,
            s.draw_calls,
            s.atlas_bytes / 1024,
            s.atlas_pages
        );
        frame.overlay.push(Quad::sprite(white, 0.0, 0.0, false).scaled(state.screen.width as f32, 14.0).tint(0x000000, 170));
        state.text.draw(&mut frame.overlay, STATUS, 6.0, 2.0, &status);
    }
}

impl Module<Client> for Hud {
    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if state.settings.stats {
            Self::status(state, frame);
        }
        let (Some(boot), true) = (state.boot.as_ref(), state.room.is_some()) else { return };
        let ui = &boot.content.ui;
        let node = self.chat_input.get_or_insert_with(|| {
            let mut root = ui.chat_input.root.clone();
            for name in HIDDEN {
                if let Some(n) = root.find_mut(name) {
                    n.visible = false;
                }
            }
            root.resize(CHAT_WIDTH, CHAT_HEIGHT);
            root
        });
        if let Some(input) = node.find_mut("chat_input") {
            if self.placeholder.is_empty() {
                self.placeholder = input.caption.clone();
            }
            let typing = !state.input.is_empty();
            input.caption = if typing { state.input.clone() } else { self.placeholder.clone() };
            input.vars.insert("text_color".into(), if typing { "0x000000".into() } else { "0x777777".into() });
        }
        let origin = chat_origin(state.screen.width as i32, state.screen.height as i32, state.hud);
        state.ui.claim_rect(
            ui::skin::Rect::new(origin.0, origin.1 + INPUT_TOP, CHAT_WIDTH, CHAT_HEIGHT - INPUT_TOP),
            ui::window::Pointer::Text,
        );
        crate::windows::WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).paint(node, origin);
    }
}
