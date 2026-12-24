mod buffer;
mod paint;
mod scroll;
mod tray;

use crate::content::localization::Params;
use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{Chat as ChatMessage, IgnoreUser, UnitKind, parse_guest_room_result};

use crate::modules::game_chat::Cleared;
use crate::modules::game_chat::bubble::{ChatKind, Likeness};
use crate::modules::game_chat::arena::{PLAYER_INDEX, arena_style};
use crate::modules::game_chat::system;
use crate::modules::game_snowwar::{ArenaChat, SnowWarEvent};
use crate::windows::words::{Author, ReadText};
use proto::wire::Reader;
use render::DrawList;
use ui::skin::Rect;
use ui::window::{Context, Pointer, WindowId};

pub use self::buffer::{ChatLine, EntryKind, HistoryBuffer};
use self::buffer::time_stamp;
use self::paint::{HistoryPainter, SCROLLBAR_BACK, TRAY_BAR, TRAY_HANDLE_CLOSE, clip_from};
use self::scroll::ScrollView;
use self::tray::{Tray, TrayChange};
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};

pub const WINDOW: &str = "chat_history";
const TRAY_TOOLBAR_BOTTOM_MARGIN: i32 = 50;
const TRAY_HANDLE_OFFSET_FROM_BOTTOM: i32 = 215;
const LEGACY_WHEEL_DELTA: f64 = 120.0;
const LEGACY_WHEEL_DELTA_DIVISOR: f64 = 40.0;

const NOT_A_ROOM: i32 = -1;
const IGNORE_TITLE: &str = "chat.ignore_user.confirm.title";
const IGNORE_INFO: &str = "chat.ignore_user.confirm.info";

#[derive(Default)]
pub struct ChatHistory {
    view: ScrollView,
    tray: Tray,
    room_id: Option<i32>,
    room_change_inserted: bool,
    composer: Composer,
    scratch: DrawList,
    bar_w: i32,
    handle: Rect,
    scrollbar_x: i32,
    thumb: Rect,
    scroll_pending: bool,
    added: bool,
    ignore: Option<(u64, i32, String)>,
    ignore_rect: Option<Rect>,
    window: Option<WindowId>,
}

impl ModuleDef<Client> for ChatHistory {
    const MANIFEST: Manifest = Manifest::new("game_chat_history")
        .describe("Chat history tray at the left of the room")
        .deps(&["game_chat"])
        .autoload(41)
        .packets(&["Chat", "Shout", "Whisper", "GetGuestRoomResult", system::RESPECT_PACKET, system::MUTE_PACKET, system::PET_RESPECT_PACKET, system::PET_SUPPLEMENT_PACKET, "HandItemReceived", "SpecialSystemChat"])
        .layer(95);
}

fn now_stamp() -> String {
    let now = jiff::ZonedDateTime::now();
    time_stamp(now.hour(), now.minute(), now.second())
}

impl ChatHistory {
    fn now_ms(ctx: &Ctx) -> f64 {
        ctx.time() * 1000.0
    }

    fn covered(&self, ctx: &Ctx, x: i32, y: i32) -> bool {
        let ui = &ctx.state.ui;
        ui.under_window(x, y) && self.window.is_none_or(|id| !ui.topmost(id, x, y)) && !ui.topmost_rect(self.handle, x, y)
    }

    fn visible_width(&self) -> i32 {
        self.tray.width
    }

    fn handle_rect(&self) -> Option<Rect> {
        (self.tray.width > 0).then_some(self.handle)
    }

    fn toggle(&mut self, ctx: &Ctx) {
        let bh = ctx.state.chat_history.total_height();
        let most_recent = self.view.is_most_recent_mode(bh);
        match self.tray.toggle(most_recent, self.view.active) {
            Some(TrayChange::Opened { scroll_to_bottom }) => {
                self.scroll_pending = scroll_to_bottom;
                self.view.active = true;
            }
            Some(TrayChange::Closing { .. }) => self.view.deactivate_scrolling(),
            Some(TrayChange::Closed) | None => {}
        }
    }

    fn ask_ignore(&mut self, ctx: &mut Ctx) {
        let Some((_, id, name)) = self.ignore.take() else { return };
        self.ignore_rect = None;
        let text =
            |key: &str| ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default().fill_param("username", &name);
        let alert =
            Alert { kind: AlertKind::ConfirmThen(ConfirmAction::IgnoreUser(id)), title: text(IGNORE_TITLE), summary: text(IGNORE_INFO) };
        ctx.emit(Event::Alert(alert));
    }

    fn select(&mut self, ctx: &mut Ctx, y: i32) {
        let hit = ctx.state.chat_history.layout(self.view.top_y).find(|(e, top)| {
            let h = e.size.map_or(0, |s| s.height);
            y >= *top && y <= top + h
        });
        let Some((entry, _)) = hit else { return };
        let EntryKind::Chat(line) = &entry.kind else { return };
        self.ignore =
            line.ignore.filter(|id| *id >= 0 && !ctx.state.social.ignored.contains(id)).map(|id| (entry.serial, id, line.name.clone()));
        if line.user_index < 0 || Some(line.room_id) != self.room_id || ctx.state.units.get(line.user_index).is_none() {
            return;
        }
        let target = Some(Target::Unit(line.user_index));
        ctx.state.selected = target;
        ctx.emit(Event::Selected(target));
    }

    fn insert_chat(&mut self, ctx: &mut Ctx, message: ChatMessage, kind: ChatKind) {
        let Some(room_id) = self.room_id.filter(|_| ctx.state.room.is_some()) else { return };
        let unit = ctx.state.units.get(message.index);
        let me = ctx.state.me.as_ref().map_or(0, |m| m.id);
        let notification = ctx.state.boot.as_ref().is_some_and(|b| b.content.chat.is_notification(message.style));
        let ignore = unit
            .filter(|u| u.info.kind == UnitKind::User && u.info.web_id > 0 && u.info.web_id != me && !notification && kind != ChatKind::Notification)
            .map(|u| u.info.web_id);
        let author = Author {
            name: unit.map(|u| u.info.name.clone()).unwrap_or_default(),
            id: unit.and_then(|u| u.user_id()),
            is_mine: ctx.state.units.index_of_user(me) == Some(message.index),
        };
        let line = ChatLine {
            room_id,
            user_index: message.index,
            name: unit.map(|u| u.info.name.clone()).unwrap_or_default(),
            figure: unit.map(Likeness::of),
            color: ctx.state.chat_dress.line.bubble_color,
            text_color: ctx.state.chat_dress.line.text_color,
            text: message.text,
            style: message.style,
            kind,
            font_scale: ctx.state.chat_scale(),
            ignore,
            author,
            read: ReadText::default(),
        };
        ctx.state.chat_history.push(EntryKind::Chat(line), now_stamp());
        self.added = self.view.active;
    }
}

impl ChatHistory {
    fn insert_arena_chat(&mut self, ctx: &mut Ctx, chat: &ArenaChat) {
        let line = ChatLine {
            room_id: NOT_A_ROOM,
            user_index: PLAYER_INDEX,
            name: chat.name.clone(),
            figure: Some(Likeness::Person(parse_figure(&chat.figure))),
            color: Some(chat.color),
            text_color: None,
            text: chat.message.clone(),
            style: arena_style(chat),
            kind: ChatKind::Speak,
            font_scale: ctx.state.chat_scale(),
            ignore: None,
            author: Author { name: chat.name.clone(), ..Author::default() },
            read: ReadText::default(),
        };
        ctx.state.chat_history.push(EntryKind::Chat(line), now_stamp());
        self.added = self.view.active;
    }
}

impl Module<Client> for ChatHistory {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "GetGuestRoomResult" {
            if let Ok(result) = parse_guest_room_result(r)
                && !self.room_change_inserted
            {
                ctx.state.chat_history.push(EntryKind::RoomChange { name: result.room.name }, now_stamp());
                self.room_change_inserted = true;
            }
            return;
        }
        let message = if system::is_notification(name) { system::parse(ctx.state, name, r) } else { ChatMessage::parse(r).ok() };
        if let Some(message) = message.filter(|message| !crate::modules::game_infostand::is_blocked(ctx.state, message.index)) {
            self.insert_chat(ctx, message, crate::modules::game_chat::system::chat_kind(name));
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let dt_ms = dt as f64 * 1000.0;
        if ctx.state.cinematic.is_running() && self.tray.open {
            self.toggle(ctx);
        }
        if self.tray.open || self.tray.is_animating() {
            self.view.update(dt_ms, Self::now_ms(ctx), ctx.state.chat_history.total_height());
        }
        if let Some(TrayChange::Closed) = self.tray.update(dt_ms) {
            self.view.active = false;
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { room_id } => {
                self.room_id = Some(room_id);
                self.room_change_inserted = false;
                self.tray.reset_room();
                self.view.active = false;
                self.view.deactivate_scrolling();
            }
            Event::RoomLeft => {
                self.room_id = None;
                self.tray.reset_room();
                self.view.active = false;
                self.view.deactivate_scrolling();
            }
            Event::ClearChat(Cleared::History) => {
                ctx.state.chat_history.clear();
                self.ignore = None;
                self.view.scroll_to_bottom(0);
            }
            Event::ToggleChatHistory if ctx.state.room.is_some() && !ctx.state.cinematic.is_running() => self.toggle(ctx),
            Event::SnowWar(SnowWarEvent::Chat(ref chat)) => self.insert_arena_chat(ctx, chat),
            Event::LocalChat(ref line) => self.insert_chat(ctx, line.clone(), ChatKind::Speak),
            Event::Confirmed(ConfirmAction::IgnoreUser(id)) => ctx.post(&IgnoreUser(id)),
            _ if !self.view.active || self.tray.width <= 0 => {}
            Event::Press { x, y } | Event::Click { x, y } | Event::Wheel { x, y, .. } if self.covered(ctx, x as i32, y as i32) => {}
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if self.thumb.contains(x, y) {
                    self.view.press_thumb(y);
                } else if y < self.view.viewport_h && x < self.scrollbar_x && x < self.visible_width() {
                    self.view.press_history(y);
                }
            }
            Event::Hover { y, .. } if self.view.dragging() => {
                let bh = ctx.state.chat_history.total_height();
                self.view.moved(y as i32, bh, self.view.viewport_h);
            }
            Event::Release { x, y } => {
                let bh = ctx.state.chat_history.total_height();
                if self.view.release(y as i32, bh) {
                    if self.ignore_rect.is_some_and(|r| r.contains(x as i32, y as i32)) {
                        self.ask_ignore(ctx);
                    } else if ctx.state.text.words.spots.at(&ctx.state.ui, x as i32, y as i32).is_none() {
                        self.select(ctx, y as i32);
                    }
                }
            }
            Event::Click { x, y } if self.handle_rect().is_some_and(|r| r.contains(x as i32, y as i32)) => self.toggle(ctx),
            Event::Wheel { steps, x, y } if (x as i32) < self.tray.width + self.bar_w && (y as i32) < self.view.viewport_h => {
                let delta = steps as f64 * LEGACY_WHEEL_DELTA / LEGACY_WHEEL_DELTA_DIVISOR;
                let (now, bh) = (Self::now_ms(ctx), ctx.state.chat_history.total_height());
                self.view.wheel(delta, now, bh);
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if ctx.state.room.is_none() || ctx.state.cinematic.is_running() || (self.tray.width <= 0 && !self.tray.open) {
            return;
        }
        let state = &mut *ctx.state;
        let (screen_h, width) = (state.screen.height as i32, self.tray.width);
        let vh = screen_h - TRAY_TOOLBAR_BOTTOM_MARGIN;
        let mut painter = HistoryPainter {
            skins: &boot.content.chat,
            avatar: &boot.content.avatar,
            assets: &mut state.assets,
            text: &mut state.text,
            composer: &mut self.composer,
            gamedata: &boot.gamedata,
            compositions: &mut state.compositions,
        };
        painter.measure(&mut state.chat_history, &mut self.scratch);
        let bh = state.chat_history.total_height();
        if self.view.viewport_h != vh {
            self.view.set_viewport(vh, bh);
        }
        if std::mem::take(&mut self.scroll_pending) {
            self.view.scroll_to_bottom(bh);
        }
        if self.added && state.chat_history.last_measured() {
            self.added = false;
            self.view.entry_added(bh);
        }
        self.bar_w = painter.image(TRAY_BAR).map_or(0, |t| t.w as i32);
        let handle = painter.image(TRAY_HANDLE_CLOSE).map_or((0, 0), |t| (t.w as i32, t.h as i32));
        self.handle = Rect::new(width + self.bar_w, screen_h - TRAY_HANDLE_OFFSET_FROM_BOTTOM, handle.0, handle.1);
        let out = &mut frame.overlay;
        if width <= 0 {
            return;
        }
        let id = *self.window.get_or_insert_with(WindowId::next);
        let quads = out.quads.len();
        painter.background(out, width, vh);
        if self.view.active {
            let start = out.quads.len();
            self.ignore_rect = None;
            for (entry, y) in state.chat_history.layout_mut(self.view.top_y) {
                let h = entry.size.map_or(0, |s| s.height);
                if y + h >= 0 && y <= vh {
                    painter.read(&mut self.scratch, entry);
                    painter.entry(out, entry, y, (id, Rect::new(0, 0, width, vh)));
                }
                if self.ignore.as_ref().is_some_and(|(serial, _, _)| *serial == entry.serial) {
                    self.ignore_rect = painter.ignore_rect(entry, y);
                }
            }
            if let Some(rect) = self.ignore_rect {
                painter.ignore(out, rect);
            }
            let back_w = painter.image(SCROLLBAR_BACK).map_or(0, |t| t.w as i32);
            self.scrollbar_x = (width - back_w).max(0);
            let (thumb_y, thumb_h) = self.view.thumb(vh, bh);
            self.thumb = Rect::new(self.scrollbar_x, thumb_y, back_w, thumb_h);
            painter.scrollbar(out, self.scrollbar_x, vh, (thumb_y, thumb_h));
            clip_from(out, start, width.min(state.screen.width as i32), vh);
        }
        painter.chrome(out, width, vh, self.handle.y);
        state.ui.roll.note_named(id, WINDOW);
        state.ui.claim_window(id, Context::Tray, Rect::new(0, 0, width + self.bar_w, vh), Some(Pointer::Arrow), quads..out.quads.len());
        state.text.words.spots.point(&mut state.ui, id);
        state.ui.claim_rect(self.handle, Pointer::Hand);
    }
}
