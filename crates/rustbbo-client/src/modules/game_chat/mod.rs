use std::collections::VecDeque;

use rustbbo_core::{Manifest, Module, ModuleDef};
use rustbbo_proto::messages::Chat as ChatMessage;
use rustbbo_proto::wire::Reader;

use rustbbo_render::Quad;

use crate::engine::text::{FontFace, Style};
use crate::host::{Client, Ctx, Event, Frame};

const HISTORY: usize = 64;
const BUBBLE_SECONDS: f64 = 14.0;
const BUBBLE_RISE: f32 = 26.0;
const NAME: Style = Style::new(FontFace::VolterBold, 9, 0x000000);
const BODY: Style = Style::new(FontFace::Volter, 9, 0x000000);

#[derive(Debug, Clone)]
pub struct Line {
    pub index: i32,
    pub text: String,
    pub kind: &'static str,
    pub at: f64,
}

#[derive(Default)]
pub struct Chat {
    lines: VecDeque<Line>,
    tracking: i32,
}

impl ModuleDef<Client> for Chat {
    const MANIFEST: Manifest = Manifest::new("game_chat").describe("Room chat log and sending").packets(&["Chat", "Shout", "Whisper"]);
}

impl Chat {
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }
}

impl Module<Client> for Chat {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let Ok(m) = ChatMessage::parse(r) else { return };
        let kind = match name {
            "Shout" => "shout",
            "Whisper" => "whisper",
            _ => "chat",
        };
        log::info!("[{kind}] #{}: {}", m.index, m.text);
        if self.lines.len() == HISTORY {
            self.lines.pop_front();
        }
        self.lines.push_back(Line { index: m.index, text: m.text, kind, at: ctx.time() });
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomEntered { .. } => {
                self.tracking = 0;
                self.lines.clear();
            }
            Event::Text(text) if !text.trim().is_empty() => {
                let tracking = self.tracking;
                self.tracking += 1;
                ctx.send("Chat", |w| {
                    w.str(text.trim()).int(0).int(tracking);
                });
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(view) = state.room.as_ref() else { return };
        let now = ctx.bus.time;
        let center = state.screen.center();
        let white = state.screen.white;
        let recent: Vec<&Line> = self.lines.iter().rev().take_while(|l| now - l.at < BUBBLE_SECONDS).collect();
        for (i, line) in recent.iter().enumerate() {
            let unit = state.units.get(line.index);
            let name = unit.map_or("?", |u| u.info.name.as_str());
            let x = unit.and_then(|u| view.screen(u.motion.position())).map_or(center[0], |(sx, _, _)| sx as f32 + center[0]);
            let y = 70.0 + (recent.len() - 1 - i) as f32 * BUBBLE_RISE;
            let label = format!("{name}: ");
            let w = state.text.width(NAME, &label) + state.text.width(BODY, &line.text) + 16.0;
            let left = (x - w / 2.0).round();
            let fill = if line.kind == "whisper" {
                0xD8E6F0
            } else if line.kind == "shout" {
                0xFFF3C4
            } else {
                0xFFFFFF
            };
            frame.overlay.push(Quad::sprite(white, left - 1.0, y - 1.0, false).scaled(w + 2.0, 21.0).tint(0x000000, 255));
            frame.overlay.push(Quad::sprite(white, left, y, false).scaled(w, 19.0).tint(fill, 255));
            let pen = state.text.draw(&mut frame.overlay, NAME, left + 8.0, y + 4.0, &label);
            state.text.draw(&mut frame.overlay, BODY, left + 8.0 + pen, y + 4.0, &line.text);
        }
    }
}
