use assets::gamedata::Gamedata;
use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::FigureEntry;
use avatar::kind;
use proto::messages::BubbleWidth;
use render::{Blend, DrawList, Quad, TexRect};

use super::markup::{self, Look, Piece};
use crate::content::{AvatarContent, BubbleSkin, ChatSkins};
use crate::engine::assets::AssetStore;
use crate::engine::compose::Compositions;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};
use crate::portrait::{Faces, face_crop};
use crate::view::nine_slice;

const POINTER_LEFT: i32 = 28;
const POINTER_RIGHT: i32 = 15;
const FACE_DIRECTION: u8 = 2;
const WHISPER_ALPHA: u8 = 153;
const ZOOM_ENABLED: &str = "zoom.enabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatKind {
    #[default]
    Speak,
    Shout,
    Whisper,
}

impl ChatKind {
    pub fn of(name: &str) -> Self {
        match name {
            "shout" | "Shout" => ChatKind::Shout,
            "whisper" | "Whisper" => ChatKind::Whisper,
            _ => ChatKind::Speak,
        }
    }
}

fn italic(face: FontFace) -> FontFace {
    match face {
        FontFace::Ubuntu => FontFace::UbuntuItalic,
        FontFace::UbuntuBold => FontFace::UbuntuBoldItalic,
        other => other,
    }
}

fn js_round(v: f32) -> f32 {
    (v + 0.5).floor()
}

pub fn max_width(width: BubbleWidth) -> f32 {
    match width {
        BubbleWidth::Normal => 350.0,
        BubbleWidth::Thin => 240.0,
        BubbleWidth::Wide => 2000.0,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Anchor {
    User { max_width: f32 },
    Left { x: f32, max_width: f32 },
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Painted {
    pub height: f32,
    pub extent: f32,
    pub rect: [f32; 4],
    pub selectable: bool,
}

pub struct Bubble<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub style: i32,
    pub figure: Option<&'a [FigureEntry]>,
    pub user_x: f32,
    pub kind: ChatKind,
}

pub struct BubblePainter<'a> {
    pub skins: &'a ChatSkins,
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub compositions: &'a mut Compositions,
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub out: &'a mut DrawList,
}

struct Run {
    text: String,
    style: Style,
    width: f32,
}

#[derive(Default)]
struct Line {
    runs: Vec<Run>,
    width: f32,
}

const BUBBLE_ANTIALIAS: Antialias = Antialias::Advanced { sharpness: 80, thickness: -15 };

fn piece_style(body: Style, look: Look) -> Style {
    Style { face: if look.bold { body.face.bold() } else { body.face }, color: look.color.unwrap_or(body.color), ..body }
}

fn wrap(text: &mut TextCache, body: Style, label: Run, pieces: &[Piece], width: f32) -> Vec<Line> {
    let mut lines = vec![Line { width: label.width, runs: vec![label] }];
    for piece in pieces {
        let (content, look) = match piece {
            Piece::Break => {
                lines.push(Line::default());
                continue;
            }
            Piece::Text(content, look) => (content, *look),
        };
        let style = piece_style(body, look);
        let space = text.width(style, " ");
        for (i, word) in content.split(' ').enumerate() {
            let w = text.width(style, word);
            let line = lines.last_mut().expect("one line");
            let gap = if i > 0 { space } else { 0.0 };
            if line.width + gap + w > width && line.width > 0.0 && !word.is_empty() {
                lines.push(Line { runs: vec![Run { text: word.to_string(), style, width: w }], width: w });
                continue;
            }
            let joined = if i > 0 { format!(" {word}") } else { word.to_string() };
            line.width += gap + w;
            line.runs.push(Run { text: joined, style, width: gap + w });
        }
    }
    lines
}

impl BubblePainter<'_> {
    fn image(&mut self, asset: &str) -> Option<TexRect> {
        let bundle = &self.skins.bundle;
        self.assets.image(asset, || bundle.url(asset)).filter(|t| t.w > 0)
    }

    pub fn paint(&mut self, bubble: Bubble, top: f32, width: BubbleWidth, composer: &mut Composer) -> Painted {
        self.paint_anchored(bubble, Anchor::User { max_width: max_width(width) }, top, composer)
    }

    pub fn paint_anchored(&mut self, bubble: Bubble, anchor: Anchor, top: f32, composer: &mut Composer) -> Painted {
        let empty = Painted::default();
        let (asset, skin) = self.skins.style(bubble.style);
        let (Some(base), pointer, color) = (
            self.image(&format!("style_{asset}_chat_bubble_base")),
            self.image(&format!("style_{asset}_chat_bubble_pointer")),
            self.image(&format!("style_{asset}_chat_bubble_color")),
        ) else {
            return empty;
        };
        let BubbleSkin { margins: [ml, mt, mr, mb], .. } = skin;
        let whisper = bubble.kind == ChatKind::Whisper && !skin.anonymous;
        let shout = bubble.kind == ChatKind::Shout;
        let face = if whisper { italic(skin.font_face) } else { skin.font_face };
        let alpha = if whisper { WHISPER_ALPHA } else { 255 };
        let plain = Style { alpha, ..Style::new(face, skin.font_size, skin.text_color).with_antialias(BUBBLE_ANTIALIAS) };
        let bold = Style { face: face.bold(), ..plain };
        let body = if shout { bold } else { plain };
        let label = if skin.anonymous { String::new() } else { format!("{}: ", bubble.name) };
        let label = Run { width: self.text.width(bold, &label), text: label, style: bold };
        let max_width = match anchor {
            Anchor::User { max_width } | Anchor::Left { max_width, .. } => max_width,
        };
        let inner = max_width - (ml + mr) as f32;
        let pieces = markup::parse(bubble.text, self.skins.is_notification(bubble.style), skin.text_color);
        let lines = wrap(self.text, body, label, &pieces, inner);
        let line_h = self.text.line_height(body).round();
        let text_w = lines.iter().map(|l| l.width).fold(0.0, f32::max);
        let width = (text_w + (ml + mr) as f32).min(max_width).max(base.w as f32).round();
        let height = (lines.len() as f32 * line_h + (mt + mb) as f32).max(base.h as f32).round();
        let x = match anchor {
            Anchor::User { .. } => (bubble.user_x - width / 2.0).round(),
            Anchor::Left { x, .. } => x.round(),
        };
        let y = top.round();
        nine_slice(self.out, base, skin.slice, [x, y, width, height], 0xFFFFFF, Blend::Normal);
        if let Some(color) = color {
            let user = bubble.figure.and_then(|f| self.avatar.figure.part_color(f, kind!("ch"))).unwrap_or(0);
            nine_slice(self.out, color, skin.slice, [x, y, width, height], user, Blend::Darken);
        }
        let multiline = lines.len() > 1;
        let emblem = match (multiline, skin.emblem_multiline) {
            (true, Some(at)) => self.image(&format!("style_{asset}_chat_bubble_emblem_multiline")).map(|t| (t, at)),
            _ => None,
        }
        .or_else(|| skin.emblem.and_then(|at| self.image(&format!("style_{asset}_chat_bubble_emblem")).map(|t| (t, at))));
        if let Some((tex, [ex, ey])) = emblem {
            self.out.push(Quad::sprite(tex, x + ex as f32, y + ey as f32, false));
        }
        let mut extent = height;
        let mut pointer_h = 0.0;
        if let Some(p) = pointer.filter(|_| !skin.anonymous) {
            let [left, right] = skin.pointer_margins.unwrap_or([POINTER_LEFT, POINTER_RIGHT]);
            let relative = match anchor {
                Anchor::User { .. } => (bubble.user_x - x) as i32,
                Anchor::Left { .. } => left,
            };
            let px = left.max((width as i32 - right).min(relative)) as f32;
            let py = height - (base.h as f32 - skin.pointer_y as f32);
            extent = extent.max(py + p.h as f32);
            pointer_h = p.h as f32;
            self.out.push(Quad::sprite(p, x + px, y + py, false));
        }
        if let Some([fx, fy]) = skin.face {
            let icon = self.image(&format!("style_{asset}_icon"));
            let image = match (icon, bubble.figure) {
                (Some(icon), _) => Some(icon),
                (None, Some(figure)) => self.face(composer, figure, height as i32),
                (None, None) => None,
            };
            if let Some(tex) = image {
                let tex = if tex.h as f32 > height && icon.is_some() {
                    tex.sub(0, tex.h - height as u16, tex.w, height as u16).unwrap_or(tex)
                } else {
                    tex
                };
                let (w, h) = (tex.w as f32, tex.h as f32);
                let mut face_x = fx as f32 - w / 2.0;
                let mut face_y = (fy as f32 - h / 2.0).max(1.0);
                if self.skins.is_notification(bubble.style) {
                    face_y = (extent / 2.0 - h / 2.0).max(1.0);
                    face_x -= 0.5;
                    if !skin.anonymous {
                        face_y -= pointer_h / 2.0 - 1.0;
                    }
                }
                self.out.push(Quad::sprite(tex, x + js_round(face_x), y + js_round(face_y), false));
            }
        }
        let (tx, ty) = (x + ml as f32, y + mt as f32);
        for (i, line) in lines.iter().enumerate() {
            let ly = ty + i as f32 * line_h;
            let mut pen = tx;
            for run in &line.runs {
                self.text.draw(self.out, run.style, pen, ly, &run.text);
                pen += run.width;
            }
        }
        Painted { height, extent, rect: [x, y, width, height], selectable: !skin.anonymous }
    }

    fn face(&mut self, composer: &mut Composer, figure: &[FigureEntry], bubble_height: i32) -> Option<TexRect> {
        let zoom = self.gamedata.variables.get(ZOOM_ENABLED).is_some_and(|v| v == "1" || v == "true");
        let (scale, factor) = if zoom { (Scale::Large, 0.5) } else { (Scale::Small, 1.0) };
        let mut crop = face_crop(FACE_DIRECTION, factor);
        if crop.height > bubble_height {
            crop.y += crop.height - bubble_height;
            crop.height = bubble_height;
        }
        let mut faces = Faces { avatar: self.avatar, gamedata: self.gamedata, assets: self.assets };
        let portrait = Portrait { scale, dir: FACE_DIRECTION, head_only: true };
        faces.avatar_image(composer, self.compositions, figure, portrait, zoom, Some(crop))
    }
}
