use rustbbo_core::{Manifest, Module, ModuleDef};
use rustbbo_render::Quad;

use crate::engine::text::{FontFace, Style};
use crate::host::{Client, Ctx, Frame, Link};

const STATUS: Style = Style::new(FontFace::Volter, 9, 0xFFFFFF);
const INPUT: Style = Style::new(FontFace::Ubuntu, 13, 0x000000);
const HINT: Style = Style::new(FontFace::Ubuntu, 13, 0x8A8A8A);

#[derive(Default)]
pub struct Hud;

impl ModuleDef<Client> for Hud {
    const MANIFEST: Manifest = Manifest::new("client_hud").describe("Status line and chat input").autoload(20).layer(100);
}

impl Module<Client> for Hud {
    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let white = state.screen.white;
        let (w, h) = (state.screen.width as f32, state.screen.height as f32);
        let link = match state.net.link {
            Link::Offline => "offline",
            Link::Connecting => "connecting",
            Link::Handshaking => "handshake",
            Link::Online => "online",
        };
        let room = state.room.as_ref().map_or(String::from("no room"), |r| format!("room {} ({})", r.room_id, r.model));
        let s = state.stats;
        let status = format!(
            "Rustbbo  {link}  {room}  {:.0} fps  {} quads  {} draws  atlas {} KiB/{} pages  glyphs {}",
            s.fps,
            s.quads,
            s.draw_calls,
            s.atlas_bytes / 1024,
            s.atlas_pages,
            state.text.glyph_count()
        );
        frame.overlay.push(Quad::sprite(white, 0.0, 0.0, false).scaled(w, 18.0).tint(0x000000, 170));
        state.text.draw(&mut frame.overlay, STATUS, 8.0, 4.0, &status);
        if state.room.is_none() {
            return;
        }
        let (bx, by, bw) = ((w - 420.0).max(0.0) / 2.0, h - 44.0, 420.0f32.min(w));
        frame.overlay.push(Quad::sprite(white, bx - 1.0, by - 1.0, false).scaled(bw + 2.0, 30.0).tint(0x000000, 255));
        frame.overlay.push(Quad::sprite(white, bx, by, false).scaled(bw, 28.0).tint(0xFFFFFF, 255));
        if state.input.is_empty() {
            state.text.draw(&mut frame.overlay, HINT, bx + 10.0, by + 6.0, "Click to talk...");
        } else {
            let pen = state.text.draw(&mut frame.overlay, INPUT, bx + 10.0, by + 6.0, &state.input);
            frame.overlay.push(Quad::sprite(white, bx + 11.0 + pen, by + 6.0, false).scaled(1.0, 16.0).tint(0x000000, 255));
        }
    }
}
