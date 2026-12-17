pub mod bubble;
mod commands;
mod markup;
mod mode;

use std::collections::VecDeque;

use avatar::compose::Composer;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::Chat as ChatMessage;
use proto::wire::Reader;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};

const HISTORY: usize = 64;
const BUBBLE_SECONDS: f64 = 14.0;
const BUBBLE_TOP: f32 = 40.0;
const BUBBLE_GAP: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct Line {
    pub index: i32,
    pub text: String,
    pub kind: &'static str,
    pub style: i32,
    pub at: f64,
}

#[derive(Default)]
pub struct Chat {
    lines: VecDeque<Line>,
    tracking: i32,
    composer: Composer,
    targets: Vec<([f32; 4], i32)>,
}

impl ModuleDef<Client> for Chat {
    const MANIFEST: Manifest = Manifest::new("game_chat").describe("Room chat log and sending").packets(&["Chat", "Shout", "Whisper"]);
}

impl Chat {
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }
}

const STYLES_ENABLED: &str = "custom.chat.styles.enabled";
const NORMAL_STYLE: i32 = 0;

fn chat_style(ctx: &mut Ctx) -> i32 {
    let enabled = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(STYLES_ENABLED)).as_deref() == Some("true");
    if !enabled {
        return NORMAL_STYLE;
    }
    let chat = &mut ctx.state.chat_style;
    if let Some(chosen) = chat.chosen.take()
        && chosen != chat.preferred
    {
        chat.preferred = chosen;
        let (style, size) = (chosen, chat.font_mode);
        ctx.send("SetChatStylePreference", |w| {
            w.int(style).int(size);
        });
    }
    ctx.state.chat_style.preferred
}

fn with_modes<T>(ctx: &Ctx, f: impl FnOnce(&mode::Modes) -> T) -> T {
    let text =
        |key: &str, default: &str| ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| default.to_string());
    let (whisper, shout, speak) = (
        text(mode::WHISPER_KEY, mode::WHISPER_DEFAULT),
        text(mode::SHOUT_KEY, mode::SHOUT_DEFAULT),
        text(mode::SPEAK_KEY, mode::SPEAK_DEFAULT),
    );
    f(&mode::Modes { whisper: &whisper, shout: &shout, speak: &speak })
}

pub fn start_whisper(ctx: &mut Ctx, name: &str) {
    ctx.state.input = with_modes(ctx, |m| m.whisper_prefix(name));
    ctx.state.focus = None;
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
        self.lines.push_back(Line { index: m.index, text: m.text, kind, style: m.style, at: ctx.time() });
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomEntered { .. } => {
                self.tracking = 0;
                self.lines.clear();
                self.targets.clear();
            }
            &Event::Click { x, y } => {
                let hit = self.targets.iter().rev().find(|(r, _)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]);
                if let Some(&(_, index)) = hit.filter(|(_, i)| *i >= 0) {
                    ctx.state.selected = Some(Target::Unit(index));
                    ctx.emit(Event::Selected(Some(Target::Unit(index))));
                }
            }
            Event::Text(text) if !text.trim().is_empty() => match commands::parse(text.trim()) {
                Some(commands::Command::Expression(kind)) => ctx.send("AvatarExpression", |w| {
                    w.int(kind);
                }),
                Some(commands::Command::Sign(sign)) => ctx.send("Sign", |w| {
                    w.int(sign);
                }),
                Some(commands::Command::Zoom(level)) => ctx.emit(Event::Zoom { level }),
                Some(commands::Command::Fullscreen) => ctx.state.screen.fullscreen = !ctx.state.screen.fullscreen,
                Some(commands::Command::WiredMenu(link)) => {
                    if let Some(link) = crate::modules::game_wired_menu::MenuLink::parse(link) {
                        ctx.emit(Event::WiredMenu(link));
                    }
                }
                Some(commands::Command::PlayTest) => ctx.emit(Event::WiredMenu(crate::modules::game_wired_menu::MenuLink::SwitchPlayTest)),
                None => {
                    let style = chat_style(ctx);
                    let out = with_modes(ctx, |m| m.split(text.trim()));
                    match out.kind {
                        mode::Kind::Whisper(to) => ctx.send("Whisper", |w| {
                            w.str(&format!("{to} {}", out.text)).int(style);
                        }),
                        mode::Kind::Shout => ctx.send("Shout", |w| {
                            w.str(&out.text).int(style);
                        }),
                        mode::Kind::Speak => {
                            let tracking = self.tracking;
                            self.tracking += 1;
                            ctx.send("Chat", |w| {
                                w.str(&out.text).int(style).int(tracking);
                            });
                        }
                    }
                    ctx.state.input = out.keep;
                }
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.bus.time;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        let mut painter = bubble::BubblePainter {
            skins: &boot.content.chat,
            avatar: &boot.content.avatar,
            gamedata: &boot.gamedata,
            compositions: &mut state.compositions,
            assets: &mut state.assets,
            text: &mut state.text,
            out: &mut frame.overlay,
        };
        let recent: Vec<&Line> = self.lines.iter().rev().take_while(|l| now - l.at < BUBBLE_SECONDS).collect();
        let mut top = BUBBLE_TOP;
        self.targets.clear();
        for line in recent.iter().rev() {
            let unit = state.units.get(line.index);
            let user_x = unit.and_then(|u| view.screen(u.motion.position())).map_or(center[0], |(sx, _, _)| sx as f32 + center[0]);
            let bubble = bubble::Bubble {
                name: unit.map_or("", |u| u.info.name.as_str()),
                text: &line.text,
                style: line.style,
                figure: unit.map(|u| u.figure.as_slice()),
                user_x,
                kind: bubble::ChatKind::of(line.kind),
            };
            let painted = painter.paint(bubble, top, state.preferences.chat.bubble_width, &mut self.composer);
            if painted.selectable && unit.is_some() {
                let [x, y, w, h] = painted.rect;
                state.ui.claim_rect(ui::skin::Rect::new(x as i32, y as i32, w as i32, h as i32), ui::window::Pointer::Arrow);
                self.targets.push((painted.rect, line.index));
            }
            top += painted.height + BUBBLE_GAP;
        }
    }
}
