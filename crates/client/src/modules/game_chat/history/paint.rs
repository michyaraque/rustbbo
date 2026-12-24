use assets::gamedata::Gamedata;
use avatar::compose::Composer;

use crate::engine::compose::Compositions;
use plugins::events::TextPlace;
use proto::messages::BubbleWidth;
use render::{Blend, Clip, DrawList, Quad, TexRect};

use super::buffer::{ChatLine, ENTRY_VERTICAL_OVERLAP, Entry, EntryKind, EntrySize, HistoryBuffer};
use super::tray::TIMESTAMP_FIXED_WIDTH;
use crate::content::{AvatarContent, ChatSkins};
use crate::engine::assets::AssetStore;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};
use crate::modules::game_chat::bubble::{Anchor, Bubble, BubblePainter, Likeness, Painted, max_width};
use crate::scene::painter::nine_slice;
use crate::windows::words::{Reader, Said, Surface};
use ui::window::WindowId;
use ui::skin::Rect;

const LEFT_MARGIN: i32 = 3;
const ENTRY_TOP_PADDING: i32 = 3;
const ROOM_CHANGE_TOP_MARGIN: i32 = 4;
const ROOM_CHANGE_NAME_X: i32 = TIMESTAMP_FIXED_WIDTH + 20;
const ROOM_CHANGE_EXTRA: i32 = 5;
const TEXT_GUTTER: f32 = 2.0;
const HISTORY_ANTIALIAS: Antialias = Antialias::Advanced { sharpness: 80, thickness: -15 };
const TIMESTAMP: Style = Style::new(FontFace::UbuntuItalic, 12, 0xA0A0A0).with_antialias(HISTORY_ANTIALIAS);
const ROOM_NAME: Style = Style::new(FontFace::Ubuntu, 12, 0xFF0000).with_antialias(HISTORY_ANTIALIAS);
const TRAY_BACKGROUND: (u32, u8) = (0x24231E, 0xA2);
const SCROLLBAR_BACK_SLICE: [u16; 4] = [2, 2, 5, 5];
const SCROLLBAR_THUMB_SLICE: [u16; 4] = [2, 2, 1, 1];
const SCROLLBAR_THUMB_X: f32 = 2.0;
pub const TRAY_BAR: &str = "tray_bar";
pub const TRAY_HANDLE_CLOSE: &str = "tray_handle_close";
pub const SCROLLBAR_BACK: &str = "scrollbar_back";
const SCROLLBAR_THUMB: &str = "scrollbar_thumb";
const ROOM_CHANGE: &str = "room_change";
const IGNORE: &str = "close_x";
const IGNORE_GAP: i32 = 5;

pub struct HistoryPainter<'a> {
    pub skins: &'a ChatSkins,
    pub avatar: &'a AvatarContent,
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub composer: &'a mut Composer,
    pub gamedata: &'a Gamedata,
    pub compositions: &'a mut Compositions,
}

fn bubble_of(line: &ChatLine, x: f32) -> Bubble<'_> {
    Bubble {
        name: &line.name,
        text: &line.text,
        style: line.style,
        figure: line.figure.as_ref().map(Likeness::portrayed),
        color: line.color,
        text_color: line.text_color,
        user_x: x,
        kind: line.kind,
        hide_name: false,
    }
}

impl HistoryPainter<'_> {
    pub fn image(&mut self, asset: &str) -> Option<TexRect> {
        let bundle = &self.skins.bundle;
        self.assets.image(asset, || bundle.url(asset)).filter(|t| t.w > 0)
    }

    fn painter<'p>(&'p mut self, out: &'p mut DrawList, line: &ChatLine) -> (BubblePainter<'p>, &'p mut Composer) {
        let painter = BubblePainter {
            skins: self.skins,
            avatar: self.avatar,
            gamedata: self.gamedata,
            compositions: self.compositions,
            assets: self.assets,
            text: self.text,
            out,
            font_scale: line.font_scale,
        };
        (painter, self.composer)
    }

    pub fn read(&mut self, out: &mut DrawList, entry: &mut Entry) {
        let EntryKind::Chat(line) = &mut entry.kind else { return };
        if line.read.is_unasked(&self.text.words) {
            let text = self.painter(out, line).0.plain(&bubble_of(line, 0.0));
            line.read.ask(&self.text.words, Said { place: TextPlace::History, author: line.author.clone(), text });
        }
        line.read.follow(&mut self.text.words);
    }

    fn bubble(&mut self, out: &mut DrawList, line: &ChatLine, (x, y): (f32, f32), reader: Option<Reader>) -> Painted {
        let (mut painter, composer) = self.painter(out, line);
        let anchor = Anchor::Left { x, max_width: max_width(BubbleWidth::Normal) };
        painter.paint_anchored(bubble_of(line, x), anchor, y, composer, reader)
    }

    pub fn measure(&mut self, buffer: &mut HistoryBuffer, scratch: &mut DrawList) {
        for entry in buffer.entries_mut().filter(|e| e.size.is_none()) {
            entry.size = match &entry.kind {
                EntryKind::Chat(line) => {
                    let painted = self.bubble(scratch, line, (0.0, 0.0), None);
                    scratch.clear();
                    let extent = painted.extent.round() as i32;
                    let width = TIMESTAMP_FIXED_WIDTH + painted.rect[2].round() as i32;
                    (extent > 0).then(|| EntrySize { height: extent, overlap_y: self.skins.style(line.style).1.overlap[1], width })
                }
                EntryKind::RoomChange { .. } => {
                    let line = self.text.line_height(ROOM_NAME).round() as i32;
                    Some(EntrySize {
                        height: line + ROOM_CHANGE_EXTRA + ENTRY_VERTICAL_OVERLAP + ROOM_CHANGE_TOP_MARGIN,
                        overlap_y: 0,
                        width: 0,
                    })
                }
            };
        }
    }

    pub fn ignore_rect(&mut self, entry: &Entry, y: i32) -> Option<Rect> {
        let size = entry.size?;
        let close = self.image(IGNORE)?;
        let (w, h) = (close.w as i32, close.h as i32);
        Some(Rect::new(LEFT_MARGIN + size.width + IGNORE_GAP, y + (size.height - h) / 2, w, h))
    }

    pub fn ignore(&mut self, out: &mut DrawList, at: Rect) {
        if let Some(close) = self.image(IGNORE) {
            out.push(Quad::sprite(close, at.x as f32, at.y as f32, false));
        }
    }

    pub fn entry(&mut self, out: &mut DrawList, entry: &Entry, y: i32, (window, seen): (WindowId, Rect)) {
        let x = LEFT_MARGIN;
        match &entry.kind {
            EntryKind::Chat(line) => {
                let overlap_top = self.skins.style(line.style).1.overlap[1];
                let stamp_y = ENTRY_TOP_PADDING.max(ENTRY_TOP_PADDING + overlap_top);
                self.label(out, TIMESTAMP, x, y + stamp_y, &entry.stamp);
                let surface = Surface::Window(window);
                let read = line.read.read().cloned();
                let reader = read.map(|read| Reader { surface, text: entry.serial, read, seen: Some(seen), offset: (0, 0) });
                let _ = self.bubble(out, line, ((x + TIMESTAMP_FIXED_WIDTH) as f32, y as f32), reader);
            }
            EntryKind::RoomChange { name } => {
                if let Some(icon) = self.image(ROOM_CHANGE) {
                    let at = (x + TIMESTAMP_FIXED_WIDTH, y + 1 + ROOM_CHANGE_TOP_MARGIN);
                    out.push(Quad::sprite(icon, at.0 as f32, at.1 as f32, false));
                }
                self.label(out, TIMESTAMP, x, y + ROOM_CHANGE_TOP_MARGIN, &entry.stamp);
                self.label(out, ROOM_NAME, x + ROOM_CHANGE_NAME_X, y + ROOM_CHANGE_TOP_MARGIN, name);
            }
        }
    }

    fn label(&mut self, out: &mut DrawList, style: Style, x: i32, y: i32, text: &str) {
        self.text.draw(out, style, x as f32 + TEXT_GUTTER, y as f32 + TEXT_GUTTER, text);
    }

    pub fn background(&mut self, out: &mut DrawList, width: i32, height: i32) {
        let (color, alpha) = TRAY_BACKGROUND;
        out.push(Quad::sprite(self.text.white, 0.0, 0.0, false).scaled(width as f32, height as f32).tint(color, alpha));
    }

    pub fn chrome(&mut self, out: &mut DrawList, width: i32, height: i32, handle_y: i32) {
        let Some(bar) = self.image(TRAY_BAR) else { return };
        out.push(Quad::sprite(bar, width as f32, 0.0, false).scaled(bar.w as f32, height as f32));
        if let Some(handle) = self.image(TRAY_HANDLE_CLOSE) {
            out.push(Quad::sprite(handle, (width + bar.w as i32) as f32, handle_y as f32, false));
        }
    }

    pub fn scrollbar(&mut self, out: &mut DrawList, x: i32, height: i32, thumb: (i32, i32)) {
        if let Some(back) = self.image(SCROLLBAR_BACK) {
            nine_slice(out, back, SCROLLBAR_BACK_SLICE, [x as f32, 0.0, back.w as f32, height as f32], 0xFFFFFF, Blend::Normal);
        }
        if let Some(knob) = self.image(SCROLLBAR_THUMB) {
            let rect = [x as f32 + SCROLLBAR_THUMB_X, thumb.0 as f32, knob.w as f32, thumb.1 as f32];
            nine_slice(out, knob, SCROLLBAR_THUMB_SLICE, rect, 0xFFFFFF, Blend::Normal);
        }
    }
}

pub fn clip_from(out: &mut DrawList, start: usize, width: i32, height: i32) {
    let clip = Clip::Rect { x: 0.0, y: 0.0, w: width as f32, h: height as f32 };
    for q in out.quads[start..].iter_mut().filter(|q| q.clip == Clip::None) {
        q.clip = clip;
    }
}
