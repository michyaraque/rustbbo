mod commands;
mod flow;
pub mod history;
mod mode;
mod motion;
pub mod system;
pub mod typing;

use std::collections::VecDeque;

use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use glam::DVec3;
use proto::messages::{ChatMode, ScrollSpeed};

use framework::{Manifest, Module, ModuleDef};
use proto::messages::Chat as ChatMessage;
use proto::messages::FloodControl;
use proto::wire::Reader;

use crate::chat_bubble;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Screen};
use crate::modules::game_room::RoomView;

const HISTORY: usize = 64;
const FLOOD_CONTROL: &str = "FloodControl";
const GUILD_ADMIN: i32 = 3;
const VIEW_BOTTOM_STAGE_RATIO: f64 = 0.25;

#[derive(Debug, Clone)]
pub struct Line {
    pub index: i32,
    pub text: String,
    pub kind: &'static str,
    pub style: i32,
    pub at: f64,
}

struct Incoming {
    index: i32,
    text: String,
    kind: &'static str,
    style: i32,
    timestamp: f64,
    location: Option<DVec3>,
}

struct Shown {
    index: i32,
    layout: chat_bubble::Layout,
    figure: Option<Vec<FigureEntry>>,
    location: Option<DVec3>,
}

#[derive(Default)]
pub struct Chat {
    lines: VecDeque<Line>,
    tracking: i32,
    composer: Composer,
    targets: Vec<([f32; 4], i32)>,
    incoming: VecDeque<Incoming>,
    stage: flow::Stage<Shown>,
    settings: Option<(ChatMode, ScrollSpeed)>,
    last_chat_ms: f64,
    same_time: u32,
}

fn screen_x(screen: &Screen, view: Option<&RoomView>, location: Option<DVec3>) -> f64 {
    let half = (screen.width / 2) as f64;
    let at = location.zip(view).and_then(|(loc, view)| view.screen(loc));
    match at {
        Some((sx, _, _)) => screen.center()[0] as f64 + sx * screen.room_scale as f64,
        None => half,
    }
}

impl ModuleDef<Client> for Chat {
    const MANIFEST: Manifest = Manifest::new("game_chat")
        .describe("Room chat log and sending")
        .layer(86)
        .packets(&["Chat", "Shout", "Whisper", system::RESPECT_PACKET, system::MUTE_PACKET, FLOOD_CONTROL]);
}

impl Chat {
    fn say(&mut self, ctx: &mut Ctx, text: &str) {
        let style = chat_style(ctx);
        let out = with_modes(ctx, |m| m.split(text));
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

    fn send_plain(&mut self, ctx: &mut Ctx, text: &str) {
        let tracking = self.tracking;
        self.tracking += 1;
        let text = strip_entities(text);
        ctx.send("Chat", |w| {
            w.str(&text).int(NORMAL_STYLE).int(tracking);
        });
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }
}

fn strip_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 2..];
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && tail.as_bytes().get(digits) == Some(&b';') {
            rest = &tail[digits + 1..];
        } else {
            out.push_str("&#");
            rest = tail;
        }
    }
    out.push_str(rest);
    out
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
    ctx.state.input_selection = ui::edit::Selection::at(ctx.state.input.chars().count());
    ctx.state.focus = None;
}

impl Module<Client> for Chat {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == FLOOD_CONTROL {
            if let Ok(flood) = FloodControl::parse(r) {
                let now = ctx.time() * 1000.0;
                ctx.state.chat_block.flood(flood.seconds, now);
            }
            return;
        }
        let (m, kind) = match name {
            system::RESPECT_PACKET | system::MUTE_PACKET => match system::parse(ctx.state, name, r) {
                Some(m) => (m, if name == system::MUTE_PACKET { system::MUTE_KIND } else { system::RESPECT_KIND }),
                None => return,
            },
            _ => match ChatMessage::parse(r) {
                Ok(m) => (m, if name == "Shout" { "shout" } else if name == "Whisper" { "whisper" } else { "chat" }),
                Err(_) => return,
            },
        };
        log::info!("[{kind}] #{}: {}", m.index, m.text);
        if self.lines.len() == HISTORY {
            self.lines.pop_front();
        }
        let now = ctx.time() * 1000.0;
        self.same_time = if now == self.last_chat_ms { self.same_time + 1 } else { 0 };
        self.last_chat_ms = now;
        let location = ctx.state.units.get(m.index).map(|u| u.motion.position());
        self.incoming.push_back(Incoming {
            index: m.index,
            text: m.text.clone(),
            kind,
            style: m.style,
            timestamp: now + self.same_time as f64,
            location,
        });
        self.lines.push_back(Line { index: m.index, text: m.text, kind, style: m.style, at: ctx.time() });
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now = ctx.time() * 1000.0;
        ctx.state.chat_block.tick(now);
        let prefs = ctx.state.preferences.chat;
        if self.settings != Some((prefs.mode, prefs.scroll_speed)) {
            self.settings = Some((prefs.mode, prefs.scroll_speed));
            self.stage.refresh(prefs.mode, prefs.scroll_speed);
        }
        let state = &*ctx.state;
        if state.room.is_none() {
            self.stage.clear();
            return;
        }
        let pan_x = state.screen.camera[0] as f64;
        for slot in self.stage.slots_mut() {
            if let Some(shown) = &slot.payload {
                slot.scrolled_user_x = screen_x(&state.screen, state.room.as_ref(), shown.location) - pan_x;
            }
        }
        let frame = flow::Frame {
            dt_ms: dt as f64 * 1000.0,
            pan_x,
            view_bottom: state.screen.height as f64 * VIEW_BOTTOM_STAGE_RATIO,
            stage_width: state.screen.width as f64,
        };
        self.stage.update(&frame);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomLeft => ctx.state.chat_block.clear(),
            Event::RoomEntered { .. } => {
                ctx.state.chat_block.clear();
                self.tracking = 0;
                self.lines.clear();
                self.targets.clear();
                self.incoming.clear();
                self.stage.clear();
            }
            Event::SendChat(text) => self.send_plain(ctx, text),
            &Event::Click { x, y } if !ctx.state.ui.under_window(x as i32, y as i32) => {
                let hit = self.targets.iter().rev().find(|(r, _)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]);
                if let Some(&(_, index)) = hit.filter(|(_, i)| *i >= 0) {
                    ctx.state.selected = Some(Target::Unit(index));
                    ctx.emit(Event::Selected(Some(Target::Unit(index))));
                }
            }
            Event::Text(text) if !text.trim().is_empty() => match commands::parse(text.trim(), ctx.state.me.as_ref().is_some_and(|m| m.has_vip())) {
                Some(commands::Command::Expression(kind)) => ctx.send("AvatarExpression", |w| {
                    w.int(kind);
                }),
                Some(commands::Command::ExpressionThenChat(kind)) => {
                    ctx.send("AvatarExpression", |w| {
                        w.int(kind);
                    });
                    self.say(ctx, text.trim());
                }
                Some(commands::Command::Sign(sign)) => ctx.send("Sign", |w| {
                    w.int(sign);
                }),
                Some(commands::Command::Zoom(level)) => ctx.emit(Event::Zoom { level }),
                Some(commands::Command::Fullscreen) => ctx.state.screen.fullscreen = !ctx.state.screen.fullscreen,
                Some(commands::Command::WiredMenu(link)) => {
                    if let Some(link) = crate::modules::game_wired::menu::MenuLink::parse(link) {
                        ctx.emit(Event::WiredMenu(link));
                    }
                }
                Some(commands::Command::PlayTest) => ctx.emit(Event::WiredMenu(crate::modules::game_wired::menu::MenuLink::SwitchPlayTest)),
                Some(commands::Command::FloorPlanEditor) => {
                    if ctx.state.room.as_ref().is_some_and(|r| r.rights.controller >= GUILD_ADMIN) {
                        ctx.emit(Event::OpenFloorPlanEditor);
                    }
                }
                None => self.say(ctx, text.trim()),
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let skins = &boot.content.chat;
        let mut painter = chat_bubble::BubblePainter {
            skins,
            avatar: &boot.content.avatar,
            gamedata: &boot.gamedata,
            compositions: &mut state.compositions,
            assets: &mut state.assets,
            text: &mut state.text,
            out: &mut frame.overlay,
            font_scale: chat_bubble::font_scale(state.chat_style.font_mode),
        };
        let max_height = (chat_bubble::MAX_HEIGHT as f64 * painter.font_scale).trunc() as f32;
        let max_width = chat_bubble::max_width(state.preferences.chat.bubble_width);
        while let Some(line) = self.incoming.front() {
            let unit = state.units.get(line.index);
            let figure = unit.map(|u| u.figure.as_slice());
            let bubble = chat_bubble::Bubble {
                name: unit.map_or("", |u| u.info.name.as_str()),
                text: &line.text,
                style: line.style,
                figure,
                user_x: 0.0,
                kind: system::chat_kind(line.kind),
                hide_name: false,
            };
            let system = skins.is_system(line.style);
            let Some(layout) = painter.layout(&bubble, max_width, (!system).then_some(max_height)) else { break };
            let [x0, y0, x1, y1] = layout.bounds;
            let height = (y1 - y0) as f64;
            let ov = layout.overlap().map(|v| v as f64);
            let user_screen_x = screen_x(&state.screen, Some(view), line.location);
            let pan_x = state.screen.camera[0] as f64;
            let insert = flow::Insert {
                width: (x1 - x0) as f64,
                displayed_height: if system { height } else { height.min(max_height as f64) },
                min_height: None,
                overlap: ov,
                user_screen_x,
                scrolled_user_x: user_screen_x - pan_x,
                pan_x,
                timestamp: line.timestamp,
                view_bottom: state.screen.height as f64 * VIEW_BOTTOM_STAGE_RATIO,
            };
            let shown = Shown { index: line.index, layout, figure: figure.map(<[FigureEntry]>::to_vec), location: line.location };
            self.stage.insert(Some(shown), insert, state.screen.width as f64);
            self.incoming.pop_front();
        }
        self.targets.clear();
        for slot in self.stage.slots() {
            let Some(shown) = slot.payload.as_ref().filter(|_| slot.motion.visible) else { continue };
            let unit = state.units.get(shown.index);
            let current = unit.map(|u| u.motion.position()).or(shown.location);
            let (x, y) = (slot.motion.x as f32, slot.motion.y as f32);
            let pointer = (screen_x(&state.screen, Some(view), current) - x as f64) as i32;
            let painted = painter.draw(&shown.layout, x, y, pointer, shown.figure.as_deref(), &mut self.composer);
            if painted.selectable && unit.is_some() {
                let [x, y, w, h] = painted.rect;
                state.ui.claim_rect(ui::skin::Rect::new(x as i32, y as i32, w as i32, h as i32), ui::window::Pointer::Arrow);
                self.targets.push((painted.rect, shown.index));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::strip_entities;

    #[test]
    fn numeric_entities_are_removed_from_plain_chat() {
        assert_eq!(strip_entities("Biscuit &#9829;sit&#;"), "Biscuit sit&#;");
        assert_eq!(strip_entities("a&#12"), "a&#12");
    }
}
