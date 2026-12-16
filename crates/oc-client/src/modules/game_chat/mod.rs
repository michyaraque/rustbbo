use std::collections::VecDeque;

use oc_core::{Manifest, Module, ModuleDef};
use oc_proto::messages::Chat as ChatMessage;
use oc_proto::wire::Reader;

use crate::host::{Client, Ctx, Event};

const HISTORY: usize = 64;

#[derive(Debug, Clone)]
pub struct Line {
    pub index: i32,
    pub text: String,
    pub kind: &'static str,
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
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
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
        self.lines.push_back(Line { index: m.index, text: m.text, kind });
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
}
