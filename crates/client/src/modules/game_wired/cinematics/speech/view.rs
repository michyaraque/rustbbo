use std::fmt::Write;

use avatar::compose::{Composer, Portrait as Pose, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use plugins::events::TextPlace;
use proto::messages::{CinematicSpeech, PetFigure};
use render::{DrawList, Quad, TexRect};
use ui::layout::Node;
use ui::param::INPUT_PROCESSOR;
use ui::window::{Context, Window};

use super::place::Area;
use crate::chat::markup::{self, Markup, Piece};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Boot, State};
use crate::imaging::furni_image::FurniImages;
use crate::imaging::pet_image::{self, PetImages, PetLook};
use crate::imaging::portrait::Faces;
use crate::windows::rich_html::RichText;
use crate::windows::words::{Author, Reader, Surface};
use crate::windows::{WindowPainter, shapes};

const INK: u32 = 0x24_282C;
const PAPER: u32 = 0xFF_F8E8;
const SHADOW_ALPHA: u8 = 56;
const FRAME: &str = "frame";
const NAME: &str = "speaker_name";
const TEXT: &str = "speech_text";
const PORTRAIT: &str = "portrait";
const PORTRAITS: [&str; 3] = ["avatar", "pet", "furni"];
const NEXT: &str = "next";
const NEXT_TEXT: &str = "next_text";
const PORTRAIT_SIZE: f32 = 56.0;
const WIDTH: i32 = 420;
const WIDE: i32 = 560;
const TEXT_SIDE: i32 = 88;
const TEXT_SIDE_MIRRORED: i32 = 22;
const TEXT_MARGINS: i32 = 110;
const MIN_TEXT_WIDTH: i32 = 40;
const TEXT_CHROME: f64 = 76.0;
const NEXT_ROW: i32 = 28;
const COLUMN_GAP: f64 = 8.0;
const LARGE_FONT: u32 = 20;
const SMALL_FONT: u32 = 14;
const MIN_BODY: i32 = 100;
const TAIL: i32 = 14;
const PET_SCALE: i32 = 32;
const EAST_BY_SOUTH: u8 = 2;
const WEST_BY_SOUTH: u8 = 4;

#[derive(Debug, Clone)]
pub enum Portrait {
    Avatar(Vec<FigureEntry>),
    Pet(PetFigure),
    Furni(String),
}

impl Portrait {
    pub fn avatar(figure: &str) -> Self {
        Self::Avatar(parse_figure(figure))
    }

    pub fn pet(figure: &str) -> Self {
        Self::Pet(pet_image::pet_figure(figure))
    }

    fn slot(&self) -> &'static str {
        match self {
            Self::Avatar(_) => PORTRAITS[0],
            Self::Pet(_) => PORTRAITS[1],
            Self::Furni(_) => PORTRAITS[2],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Speaker {
    pub name: String,
    pub portrait: Portrait,
}

fn piece_letters(piece: &Piece) -> usize {
    match piece {
        Piece::Text(text, _) => text.encode_utf16().count(),
        Piece::Break | Piece::Tab => 1,
        Piece::MeasuredTab => 0,
    }
}

fn html(pieces: &[Piece], letters: usize) -> String {
    let mut out = String::new();
    let mut left = letters;
    for piece in pieces {
        if left == 0 {
            break;
        }
        match piece {
            Piece::Break => out.push_str("<br>"),
            Piece::Tab => out.push('\t'),
            Piece::MeasuredTab => {}
            Piece::Text(text, look) => {
                let mut room = left;
                let shown = text.chars().take_while(|c| {
                    let fits = c.len_utf16() <= room;
                    room = room.saturating_sub(c.len_utf16());
                    fits
                });
                let mut inner = String::with_capacity(text.len());
                for c in shown {
                    match c {
                        '&' => inner.push_str("&amp;"),
                        '<' => inner.push_str("&lt;"),
                        '>' => inner.push_str("&gt;"),
                        c => inner.push(c),
                    }
                }
                for (tag, _) in [("u", look.underline), ("i", look.italic), ("b", look.bold)].iter().filter(|(_, on)| *on) {
                    inner = format!("<{tag}>{inner}</{tag}>");
                }
                match look.color {
                    Some(color) => {
                        let _ = write!(out, "<font color=\"#{color:06X}\">{inner}</font>");
                    }
                    None => out.push_str(&inner),
                }
            }
        }
        left -= piece_letters(piece).min(left);
    }
    out
}

fn tab_stops(pieces: &[Piece], gap: f64, mut width: impl FnMut(&[Piece]) -> f64) -> Vec<f64> {
    let mut widest: Vec<f64> = Vec::new();
    for row in pieces.split(|p| *p == Piece::Break) {
        let cells: Vec<&[Piece]> = row.split(Piece::ends_cell).collect();
        for (column, cell) in cells[..cells.len() - 1].iter().enumerate() {
            let cell = if cell.is_empty() { 0.0 } else { width(cell) };
            match widest.get_mut(column) {
                Some(w) => *w = w.max(cell),
                None => widest.push(cell),
            }
        }
    }
    let mut at = 0.0;
    widest
        .into_iter()
        .map(|w| {
            at += w.ceil() + gap;
            at
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aim {
    Up,
    Down,
}

struct Fit {
    screen: (i32, i32),
    body: i32,
}

pub struct SpeechView {
    pub window: Window,
    speaker: Speaker,
    pieces: Vec<Piece>,
    pub letters: usize,
    offers_next: bool,
    mirrored: bool,
    fit: Option<Fit>,
    written: Option<(usize, RichText)>,
    tab_stops: Vec<f64>,
    outline: Vec<Quad>,
    face: Vec<Quad>,
    ink: DrawList,
    composer: Composer,
    pets: PetImages,
    furni: FurniImages,
    opacity: f32,
    tip: (i32, Aim),
    name_width: i32,
    is_whole: bool,
    author: Author,
}

impl SpeechView {
    pub fn new(layout: &Node, order: &CinematicSpeech, speaker: Speaker) -> Self {
        let mut root = layout.clone();
        root.params &= !INPUT_PROCESSOR;
        let slot = speaker.portrait.slot();
        let author = Author { name: speaker.name.clone(), ..Author::default() };
        for name in PORTRAITS {
            if let Some(node) = root.find_mut(name) {
                node.kind = "bitmap".into();
                node.visible = name == slot;
            }
        }
        let mut window = Window::new(root).in_context(Context::Room);
        window.visible = false;
        window.caption(NAME, speaker.name.clone());
        window.show(NEXT, false);
        let pieces = markup::parse(&order.text, Markup::TagsAndColumns, INK);
        Self {
            window,
            letters: pieces.iter().map(piece_letters).sum(),
            pieces,
            speaker,
            offers_next: order.next_delay_ms.is_some(),
            mirrored: order.speaker_on_right,
            fit: None,
            written: None,
            tab_stops: Vec::new(),
            outline: Vec::new(),
            face: Vec::new(),
            ink: DrawList::default(),
            composer: Composer::default(),
            pets: PetImages::default(),
            furni: FurniImages::default(),
            opacity: 0.0,
            tip: (0, Aim::Down),
            name_width: 0,
            is_whole: false,
            author,
        }
    }

    pub fn set_next(&mut self, shown: bool) {
        self.window.show(NEXT, shown);
        let params = &mut self.window.root.params;
        *params = if shown { *params | INPUT_PROCESSOR } else { *params & !INPUT_PROCESSOR };
    }

    pub fn hide(&mut self) {
        self.window.visible = false;
    }

    pub fn size(&self) -> (f64, f64) {
        (self.window.root.rect.w.into(), self.window.root.rect.h.into())
    }

    fn compose(&mut self, ui: &UiContent, text: &mut TextCache, width: i32, size: u32) -> f64 {
        let Some(node) = self.window.node_mut(TEXT) else { return 0.0 };
        node.vars.insert("font_size".into(), size.to_string().into());
        let gap = (COLUMN_GAP * f64::from(size) / f64::from(LARGE_FONT)).round().max(1.0);
        self.tab_stops = tab_stops(&self.pieces, gap, |cell| RichText::new(ui, text, node, &html(cell, usize::MAX), None, None).text_width());
        let written = html(&self.pieces, self.letters);
        let rich = RichText::with_tab_stops(ui, text, node, (&written, None), Some(width.into()), &self.tab_stops);
        let height = rich.text_height();
        self.written = Some((self.letters, rich));
        height
    }

    pub fn measure(&mut self, ui: &UiContent, text: &mut TextCache, screen: (i32, i32)) {
        if self.fit.as_ref().is_some_and(|f| f.screen == screen) {
            return;
        }
        let next_row = if self.offers_next { NEXT_ROW } else { 0 };
        let overflows = |height: f64| height + TEXT_CHROME + f64::from(next_row) > f64::from(screen.1);
        let mut width = WIDTH.min(screen.0);
        let mut text_width = (width - TEXT_MARGINS).max(MIN_TEXT_WIDTH);
        let mut height = self.compose(ui, text, text_width, LARGE_FONT);
        if overflows(height) && width < screen.0 {
            width = WIDE.min(screen.0);
            text_width = width - TEXT_MARGINS;
            height = self.compose(ui, text, text_width, LARGE_FONT);
        }
        for size in (SMALL_FONT..LARGE_FONT).rev() {
            if !overflows(height) {
                break;
            }
            height = self.compose(ui, text, text_width, size);
        }
        let text_height = height.ceil() as i32 + 6;
        let mirrored = self.mirrored;
        let root = &mut self.window.root;
        let mut text_top = 0;
        if let Some(node) = root.find_mut(TEXT) {
            node.rect.x = if mirrored { TEXT_SIDE_MIRRORED } else { TEXT_SIDE };
            (node.rect.w, node.rect.h) = (text_width, text_height);
            node.caption.clear();
            text_top = node.rect.y;
        }
        let body = (text_top + text_height + 18).max(MIN_BODY) + next_row;
        (root.rect.w, root.rect.h) = (width, body + TAIL);
        if let Some(node) = root.find_mut(FRAME) {
            (node.rect.w, node.rect.h) = (width, body + TAIL);
        }
        if let Some(next) = root.find_mut(NEXT) {
            let label = next.find(NEXT_TEXT).map_or(0, |n| crate::windows::text_width(ui, text, n));
            next.rect.w = (label + 12).max(60);
            (next.rect.x, next.rect.y) = (width - next.rect.w - 22, body - 36);
            let w = next.rect.w;
            if let Some(label) = next.find_mut(NEXT_TEXT) {
                label.rect.w = w;
            }
        }
        if let Some(node) = root.find_mut(PORTRAIT) {
            node.rect.x = if mirrored { width - node.rect.w - 16 } else { 16 };
            node.rect.y = 34 + ((body - next_row - 52 - node.rect.h) / 2).max(0);
        }
        self.name_width = root.find(NAME).map_or(0, |n| crate::windows::text_width(ui, text, n));
        self.fit = Some(Fit { screen, body });
    }

    pub fn write(&mut self, ui: &UiContent, text: &mut TextCache, letters: usize) {
        if self.written.as_ref().is_some_and(|(shown, _)| *shown == letters) {
            return;
        }
        self.is_whole = letters >= self.pieces.iter().map(piece_letters).sum();
        let Some(node) = self.window.node_mut(TEXT) else { return };
        let width = node.rect.w;
        let rich = RichText::with_tab_stops(ui, text, node, (&html(&self.pieces, letters), None), Some(width.into()), &self.tab_stops);
        self.written = Some((letters, rich));
    }

    pub fn show(&mut self, area: Area, tip: [f64; 2], opacity: f64) {
        let rect = self.window.root.rect;
        let at = (area.x.round() as i32, (area.y + (1.0 - opacity) * 5.0).round() as i32);
        self.window.origin = (at.0 - rect.x, at.1 - rect.y);
        self.window.visible = opacity > 0.0;
        self.opacity = opacity as f32;
        let along = (tip[0] - f64::from(at.0)).min(f64::from(rect.w - 24)).max(24.0).round() as i32;
        let aim = if tip[1] < area.y + f64::from(rect.h) / 2.0 { Aim::Up } else { Aim::Down };
        self.tip = (along, aim);
        let (left, plate) = self.name_plate();
        if let Some(name) = self.window.node_mut(NAME) {
            (name.rect.x, name.rect.w) = (left + 10, plate.min(rect.w - 44));
        }
    }

    fn name_plate(&self) -> (i32, i32) {
        let width = self.window.root.rect.w;
        let plate = (self.name_width + 22).min(width - 26);
        (if self.mirrored { width - plate - 12 } else { 12 }, plate)
    }

    fn draw_frame(&mut self, white: TexRect) {
        let Some(body) = self.fit.as_ref().map(|f| f.body) else { return };
        let width = self.window.root.rect.w;
        let (at, aim) = self.tip;
        let mut out = DrawList::default();
        std::mem::swap(&mut out.quads, &mut self.outline);
        out.quads.clear();
        panel(&mut out, white, (3, 25, width - 3, body - 22), 0, SHADOW_ALPHA);
        panel(&mut out, white, (0, 22, width - 3, body - 22), INK, u8::MAX);
        panel(&mut out, white, (2, 24, width - 7, body - 26), PAPER, u8::MAX);
        let base = match aim {
            Aim::Up => 24,
            Aim::Down => body - 2,
        };
        tail(&mut out, white, (at, base), (11, aim), INK);
        tail(&mut out, white, (at, base), (8, aim), PAPER);
        let (left, plate) = self.name_plate();
        panel(&mut out, white, (left, 0, plate, 28), INK, u8::MAX);
        std::mem::swap(&mut out.quads, &mut self.outline);
    }

    fn draw_face(&mut self, boot: &Boot, state: &mut State) {
        let middle = PORTRAIT_SIZE / 2.0;
        match &self.speaker.portrait {
            Portrait::Avatar(figure) => {
                let dir = if self.mirrored { WEST_BY_SOUTH } else { EAST_BY_SOUTH };
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let pose = Pose { scale: Scale::Large, dir, head_only: true };
                faces.cropped(&mut self.composer, figure, pose, [middle, middle], &mut self.face);
            }
            Portrait::Pet(figure) => {
                let look = PetLook { figure, direction: i32::from(EAST_BY_SOUTH) * 45, scale: PET_SCALE, full_body: true, posture: None };
                if let Some(size) = self.pets.render(&mut state.assets, &boot.gamedata, look, &mut self.face) {
                    let (w, h) = (size.w as f32, size.h as f32);
                    let scale = if w > PORTRAIT_SIZE || h > PORTRAIT_SIZE { 0.5 } else { 1.0 };
                    let at = |size: f32| ((PORTRAIT_SIZE - size * scale) / 2.0).floor();
                    pet_image::place(&mut self.face, at(w), at(h), scale);
                }
            }
            Portrait::Furni(class) => {
                self.face.clear();
                let color = assets::gamedata::color_index(class);
                self.furni.icon(&mut state.assets, &boot.gamedata, class, color, [middle, middle], &mut self.face);
            }
        }
    }

    pub fn draw(&mut self, boot: &Boot, state: &mut State, out: &mut DrawList) {
        if !self.window.visible {
            return;
        }
        self.draw_frame(state.screen.white);
        self.draw_face(boot, state);
        self.ink.clear();
        if let (Some((_, rich)), Some(area)) = (&self.written, self.window.rect_of(TEXT)) {
            if self.is_whole
                && state.text.words.is_wanted()
                && let Some(read) = state.text.words.find(TextPlace::WiredSpeech, &self.author, &rich.plain())
            {
                let surface = Surface::Window(self.window.id());
                let reader = Reader { surface, text: 0, read, seen: None, offset: (0, 0) };
                rich.read(&mut state.text, &mut self.ink, area.x, area.y, &reader);
            }
            rich.draw(&mut state.text, &mut self.ink, area.x, area.y);
        }
        let start = out.quads.len();
        let slots = [(FRAME, self.outline.as_slice()), (self.speaker.portrait.slot(), self.face.as_slice())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, out)
            .with_bitmaps(&slots)
            .with_content(&self.ink.quads)
            .window(&mut self.window, &mut state.ui);
        for quad in &mut out.quads[start..] {
            quad.opacity *= self.opacity;
        }
    }
}

type Box4 = (i32, i32, i32, i32);

fn bar(out: &mut DrawList, white: TexRect, (x, y, w, h): Box4, color: u32, alpha: u8) {
    shapes::rect(out, white, (x as f32, y as f32, w as f32, h as f32), color, alpha);
}

fn panel(out: &mut DrawList, white: TexRect, (x, y, w, h): Box4, color: u32, alpha: u8) {
    for part in
        [(x + 4, y, w - 8, 2), (x + 2, y + 2, w - 4, 2), (x, y + 4, w, h - 8), (x + 2, y + h - 4, w - 4, 2), (x + 4, y + h - 2, w - 8, 2)]
    {
        bar(out, white, part, color, alpha);
    }
}

fn tail(out: &mut DrawList, white: TexRect, (x, y): (i32, i32), (size, aim): (i32, Aim), color: u32) {
    for row in 0..size {
        let line = match aim {
            Aim::Up => y - row - 1,
            Aim::Down => y + row,
        };
        bar(out, white, (x - size + row, line, (size - row) * 2, 1), color, u8::MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_written_letter_by_letter() {
        let pieces = markup::parse("Hi [b]a<b[/b]\n[red]end[/red]", Markup::Tags, INK);
        let letters: usize = pieces.iter().map(piece_letters).sum();
        assert_eq!(letters, 10);
        assert_eq!(html(&pieces, 5), "Hi <b>a&lt;</b>");
        assert_eq!(html(&pieces, 7), "Hi <b>a&lt;b</b><br>");
        assert_eq!(html(&pieces, letters), "Hi <b>a&lt;b</b><br><font color=\"#8B1919\">end</font>");
        assert_eq!(html(&pieces, 0), "");
        let styled = markup::parse("[i]a[u]b[/u][/i]", Markup::Tags, INK);
        assert_eq!(html(&styled, 2), "<i>a</i><i><u>b</u></i>");
    }

    #[test]
    fn columns_end_at_the_widest_cell_plus_the_gap() {
        let pieces = markup::parse("Red [a] 3\nBlue[a]12[a]x\nplain", Markup::TagsAndColumns, INK);
        let letters = |cell: &[Piece]| cell.iter().map(piece_letters).sum::<usize>() as f64 + 0.5;
        assert_eq!(tab_stops(&pieces, 8.0, letters), vec![13.0, 24.0]);
        assert_eq!(html(&pieces, 5), "Red\t3");
        assert!(tab_stops(&markup::parse("no columns", Markup::TagsAndColumns, INK), 8.0, letters).is_empty());
    }

    #[test]
    fn a_trailing_column_still_widens_its_cell() {
        let pieces = markup::parse("Purple[a]\nRed[a]3", Markup::TagsAndColumns, INK);
        let letters = |cell: &[Piece]| cell.iter().map(piece_letters).sum::<usize>() as f64;
        assert_eq!(tab_stops(&pieces, 8.0, letters), vec![14.0]);
        assert_eq!(html(&pieces, usize::MAX), "Purple<br>Red\t3");
    }

    #[test]
    fn a_letter_outside_the_basic_plane_is_never_cut() {
        let pieces = markup::parse("a\u{1F600}b", Markup::Tags, INK);
        assert_eq!(pieces.iter().map(piece_letters).sum::<usize>(), 4);
        assert_eq!((html(&pieces, 2), html(&pieces, 3)), ("a".into(), "a\u{1F600}".into()));
    }
}
