mod arena;
pub mod bubble;
pub mod commands;
mod flow;
pub mod history;
mod incoming;
mod mode;
mod motion;
mod outgoing;
pub mod screenshot;
pub mod system;
pub mod translate;
mod translated;
pub mod typing;

use std::collections::VecDeque;

use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{Chat as ChatMessage, ChatMode, FloodControl, ScrollSpeed, UnitKind};
use plugins::events::TextPlace;
use proto::wire::Reader;

use self::arena::player_x;
use self::incoming::{Incoming, Origin};
use self::outgoing::Pending;
use self::translated::Translated;
use crate::chat::dress::LineDress;
use crate::engine::pick::Target;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame, Screen};
use crate::modules::game_room::RoomView;
use crate::modules::game_snowwar::SnowWarEvent;
use crate::windows::words::{Author, ReadText, Reader as WordReader, Said, Surface};

pub use self::mode::Kind as Voice;
pub use self::outgoing::{Speech, start_whisper};

const FLOOD_CONTROL: &str = "FloodControl";
const VIEW_BOTTOM_STAGE_RATIO: f64 = 0.25;

#[derive(Debug, Clone)]
pub struct Line {
    pub index: i32,
    pub text: String,
    pub kind: &'static str,
    pub style: i32,
    pub at: f64,
}

struct Shown {
    id: u32,
    index: i32,
    name: String,
    text: Translated,
    read: ReadText,
    author: Option<i32>,
    is_mine: bool,
    kind: &'static str,
    style: i32,
    dirty: bool,
    dress: LineDress,
    layout: bubble::Layout,
    figure: Option<bubble::Likeness>,
    face: Face,
    location: Option<DVec3>,
    offset_x: Option<f64>,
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
    outgoing: VecDeque<Pending>,
    sent: VecDeque<(String, String)>,
    toggles: Vec<([f32; 4], u32)>,
    next_id: u32,
    eject_all: String,
    chat_tracked: bool,
    completer: commands::Completer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleared {
    Screen,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Speaker,
    StyleIcon,
}

impl Face {
    fn of(kind: UnitKind) -> Self {
        match kind {
            UnitKind::Bot | UnitKind::RentableBot => Self::StyleIcon,
            _ => Self::Speaker,
        }
    }
}

fn screen_x(screen: &Screen, view: Option<&RoomView>, location: Option<DVec3>) -> f64 {
    let at = location.zip(view).and_then(|(loc, view)| view.screen(loc));
    at.map_or(f64::from(screen.width / 2), |(sx, sy, _)| screen.on_screen((sx, sy)).0)
}

impl ModuleDef<Client> for Chat {
    const MANIFEST: Manifest = Manifest::new("game_chat").describe("Room chat log and sending").layer(86).packets(&[
        "Chat",
        "Shout",
        "Whisper",
        system::RESPECT_PACKET,
        system::MUTE_PACKET,
        system::PET_RESPECT_PACKET,
        system::PET_SUPPLEMENT_PACKET,
        "HandItemReceived",
        "SpecialSystemChat",
        FLOOD_CONTROL,
    ]);
}

fn own_unit(state: &crate::host::State) -> Option<i32> {
    state.units.index_of_user(state.me.as_ref()?.id)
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
            _ if system::is_notification(name) => match system::parse(ctx.state, name, r) {
                Some(m) => (m, if name == system::MUTE_PACKET { system::MUTE_KIND } else { system::RESPECT_KIND }),
                None => return,
            },
            _ => match ChatMessage::parse(r) {
                Ok(m) => (
                    m,
                    if name == "Shout" {
                        "shout"
                    } else if name == "Whisper" {
                        "whisper"
                    } else {
                        "chat"
                    },
                ),
                Err(_) => return,
            },
        };
        let origin = if matches!(name, "Chat" | "Shout" | "Whisper") { Origin::Room } else { Origin::System };
        self.hear(ctx, m, kind, origin);
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now = ctx.time() * 1000.0;
        ctx.state.chat_block.tick(now);
        self.flush_outgoing(ctx);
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
            if let Some(shown) = slot.payload.as_ref().filter(|shown| shown.offset_x.is_none()) {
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
            Event::RoomLeft => {
                ctx.state.chat_block.clear();
                self.outgoing.clear();
            }
            Event::RoomEntered { .. } => {
                ctx.state.chat_block.clear();
                self.outgoing.clear();
                ctx.state.translation.forget();
                self.tracking = 0;
                ctx.state.sent_lines.clear();
                self.lines.clear();
                self.targets.clear();
                self.incoming.clear();
                self.stage.clear();
                self.toggles.clear();
            }
            Event::SnowWar(SnowWarEvent::ArenaEntered | SnowWarEvent::ArenaLeft) => {
                self.outgoing.clear();
                self.targets.clear();
                self.incoming.clear();
                self.stage.clear();
                self.toggles.clear();
            }
            Event::SnowWar(SnowWarEvent::Chat(chat)) => self.hear_player(chat, ctx.time() * 1000.0),
            Event::Text { line, .. } if ctx.state.snow_war.is_in_arena() => {
                if !line.trim().is_empty() {
                    ctx.state.snow_war.say(line.trim().to_owned(), ctx.bus);
                }
            }
            Event::SendChat(text) => self.send_plain(ctx, text),
            Event::Speak(speech) => self.speak_now(ctx, speech),
            Event::ClearChat(Cleared::Screen) => {
                self.targets.clear();
                self.incoming.clear();
                self.stage.clear();
                self.toggles.clear();
            }
            &Event::Complete { backward } => self.complete(ctx, backward),
            Event::Completing(options) => {
                if let Some(text) = self.completer.start(options.clone()) {
                    outgoing::write(ctx, text.to_owned());
                }
            }
            &Event::Click { x, y } if !ctx.state.ui.under_window(x as i32, y as i32) => {
                let inside = |r: &[f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
                if let Some(&(_, id)) = self.toggles.iter().rev().find(|(r, _)| inside(r)) {
                    if let Some(shown) = self.stage.slots_mut().filter_map(|s| s.payload.as_mut()).find(|s| s.id == id) {
                        shown.dirty = shown.text.toggle();
                    }
                    return;
                }
                let hit = self.targets.iter().rev().find(|(r, _)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]);
                if let Some(&(_, index)) = hit.filter(|(_, i)| *i >= 0) {
                    ctx.state.selected = Some(Target::Unit(index));
                    ctx.emit(Event::Selected(Some(Target::Unit(index))));
                }
            }
            Event::Text { line: text, shift } if !text.trim().is_empty() => self.enter(ctx, text.trim(), *shift),
            Event::LocalChat(line) => self.hear(ctx, line.clone(), "chat", Origin::Client),
            Event::Confirmed(ConfirmAction::SpecialCommand(special)) => {
                commands::confirmed(ctx, *special, &self.eject_all);
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let ctx_now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let shown = state.cinematic.shows_chat();
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let skins = &boot.content.chat;
        let font_scale = state.chat_scale();
        let mut painter = bubble::BubblePainter {
            skins,
            avatar: &boot.content.avatar,
            gamedata: &boot.gamedata,
            compositions: &mut state.compositions,
            assets: &mut state.assets,
            text: &mut state.text,
            out: &mut frame.overlay,
            font_scale,
        };
        let max_height = (bubble::MAX_HEIGHT as f64 * painter.font_scale).trunc() as f32;
        let max_width = bubble::max_width(state.preferences.chat.bubble_width);
        let now = ctx_now;
        for slot in self.stage.slots_mut() {
            let Some(shown) = slot.payload.as_mut() else { continue };
            let changed = shown.text.poll(&mut state.translation) | std::mem::take(&mut shown.dirty);
            if changed {
                shown.read.forget();
            }
            let bubble = bubble::Bubble {
                name: &shown.name,
                text: shown.text.shown(),
                style: shown.style,
                figure: shown.figure.as_ref().map(bubble::Likeness::portrayed),
                color: shown.dress.bubble_color,
                text_color: shown.dress.text_color,
                user_x: 0.0,
                kind: system::chat_kind(shown.kind),
                hide_name: false,
            };
            if shown.read.is_unasked(&painter.text.words) {
                let author = Author { name: shown.name.clone(), id: shown.author, is_mine: shown.is_mine };
                let said = Said { place: TextPlace::Bubble, author, text: painter.plain(&bubble) };
                shown.read.ask(&painter.text.words, said);
            }
            shown.read.follow(&mut painter.text.words);
            if !changed {
                continue;
            }
            let system = skins.is_system(shown.style);
            if let Some(layout) = painter.layout(&bubble, max_width, (!system).then_some(max_height)) {
                let [x0, _, x1, _] = layout.bounds;
                let (width, overlap) = ((x1 - x0) as f64, layout.overlap().map(|v| v as f64));
                shown.layout = layout;
                slot.resize(width, overlap);
            }
        }
        while let Some(line) = self.incoming.front_mut() {
            if let Some(deadline) = line.deadline {
                line.text.poll(&mut state.translation);
                if line.text.pending() && now < deadline {
                    break;
                }
                line.deadline = None;
            }
            let line = &*line;
            let speaker = line.speaker.clone().or_else(|| state.units.get(line.index).map(incoming::Speaker::of));
            let player = speaker.as_ref().and_then(|speaker| speaker.player);
            let name = speaker.as_ref().map(|speaker| speaker.name.as_str()).unwrap_or_default();
            let bubble = bubble::Bubble {
                name,
                text: line.text.shown(),
                style: line.style,
                figure: speaker.as_ref().map(|speaker| speaker.figure.portrayed()),
                color: player.map(|player| player.color).or(line.dress.bubble_color),
                text_color: line.dress.text_color,
                user_x: 0.0,
                kind: system::chat_kind(line.kind),
                hide_name: false,
            };
            let system = skins.is_system(line.style);
            let Some(layout) = painter.layout(&bubble, max_width, (!system).then_some(max_height)) else { break };
            let [x0, y0, x1, y1] = layout.bounds;
            let height = (y1 - y0) as f64;
            let ov = layout.overlap().map(|v| v as f64);
            let offset_x = player.map(|player| player.offset_x);
            let user_screen_x = match offset_x {
                Some(offset_x) => player_x(&state.screen, offset_x),
                None => screen_x(&state.screen, Some(view), line.location),
            };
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
            let (name, figure, face) = match speaker {
                Some(speaker) => (speaker.name, Some(speaker.figure), speaker.face),
                None => (String::new(), None, Face::StyleIcon),
            };
            let Some(line) = self.incoming.pop_front() else { break };
            let shown = Shown {
                id: self.next_id,
                index: line.index,
                name,
                text: line.text,
                read: ReadText::default(),
                author: line.author,
                is_mine: line.is_mine,
                kind: line.kind,
                style: line.style,
                dirty: false,
                dress: line.dress,
                layout,
                figure,
                face,
                location: line.location,
                offset_x,
            };
            self.next_id = self.next_id.wrapping_add(1);
            self.stage.insert(Some(shown), insert, state.screen.width as f64);
        }
        self.targets.clear();
        self.toggles.clear();
        if !shown {
            return;
        }
        for slot in self.stage.slots() {
            let Some(shown) = slot.payload.as_ref().filter(|_| slot.motion.visible) else { continue };
            let unit = state.units.get(shown.index);
            let current = unit.map(|u| u.motion.position()).or(shown.location);
            let (x, y) = (slot.motion.x as f32, slot.motion.y as f32);
            let user_x = match shown.offset_x {
                Some(offset_x) => player_x(&state.screen, offset_x),
                None => screen_x(&state.screen, Some(view), current),
            };
            let pointer = (user_x - x as f64) as i32;
            let figure = shown.figure.as_ref().filter(|_| shown.face == Face::Speaker).map(bubble::Likeness::portrayed);
            let first_word = painter.text.words.spots.count();
            let text = u64::from(shown.id);
            let read = shown.read.read().cloned();
            let reader = read.map(|read| WordReader { surface: Surface::Open, text, read, seen: None, offset: (0, 0) });
            let painted = painter.draw(&shown.layout, x, y, pointer, (figure, &mut self.composer), reader);
            if shown.text.has_translation()
                && let Some((quad, rect)) = translated::icon(painter.assets, painted.rect, shown.text.showing_original())
            {
                painter.out.push(quad);
                state.ui.claim_rect(
                    ui::skin::Rect::new(rect[0] as i32, rect[1] as i32, rect[2] as i32, rect[3] as i32),
                    ui::window::Pointer::Hand,
                );
                self.toggles.push((rect, shown.id));
            }
            if painted.selectable && unit.is_some() {
                let [x, y, w, h] = painted.rect;
                state.ui.claim_rect(ui::skin::Rect::new(x as i32, y as i32, w as i32, h as i32), ui::window::Pointer::Arrow);
                self.targets.push((painted.rect, shown.index));
            }
            painter.text.words.spots.claim(first_word, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::UnitKind;

    use super::*;

    #[test]
    fn bots_only_show_the_icon_of_their_bubble_style() {
        let faces = [UnitKind::User, UnitKind::Pet, UnitKind::Bot, UnitKind::RentableBot].map(Face::of);
        assert_eq!(faces, [Face::Speaker, Face::Speaker, Face::StyleIcon, Face::StyleIcon]);
    }
}
