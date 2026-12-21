use assets::gamedata::Gamedata;
use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::FigureEntry;
use avatar::kind;
use proto::messages::BubbleWidth;
use render::{Blend, Clip, DrawList, Quad, TexRect};

use crate::chat::markup;

use self::markup::{Look, Piece};
use crate::content::{AvatarContent, BubbleSkin, ChatSkins};
use crate::engine::assets::AssetStore;
use crate::engine::compose::Compositions;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};
use crate::imaging::portrait::{Faces, face_crop};
use crate::scene::painter::nine_slice;

const POINTER_LEFT: i32 = 28;
const POINTER_RIGHT: i32 = 15;
const FACE_DIRECTION: u8 = 2;
const WHISPER_ALPHA: u8 = 153;
const ZOOM_ENABLED: &str = "zoom.enabled";
const MAX_WIDTH_MARGIN: f32 = 15.0;
const TEXT_GUTTER: f32 = 2.0;
const TEXT_CLIP_EXTRA: f32 = 5.0;
pub const MAX_HEIGHT: f32 = 108.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatKind {
    #[default]
    Speak,
    Shout,
    Whisper,
    Notification,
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

pub fn font_scale(mode: i32) -> f64 {
    match mode {
        1 => 1.15,
        2 => 1.3,
        3 => 1.5,
        4 => 1.75,
        _ => 1.0,
    }
}

pub fn scaled_size(size: u16, scale: f64) -> u16 {
    (size as f64 * scale).max(1.0).round_ties_even() as u16
}

pub fn max_width(width: BubbleWidth) -> f32 {
    let width = match width {
        BubbleWidth::Normal => 350.0,
        BubbleWidth::Thin => 240.0,
        BubbleWidth::Wide => 2000.0,
    };
    width - MAX_WIDTH_MARGIN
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
    pub hide_name: bool,
}

pub struct BubblePainter<'a> {
    pub skins: &'a ChatSkins,
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub compositions: &'a mut Compositions,
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub out: &'a mut DrawList,
    pub font_scale: f64,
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

struct StyleAssets {
    base: String,
    pointer: String,
    color: String,
    emblem: String,
    emblem_multiline: String,
    icon: String,
}

impl StyleAssets {
    fn of(asset: &str) -> Self {
        Self {
            base: format!("style_{asset}_chat_bubble_base"),
            pointer: format!("style_{asset}_chat_bubble_pointer"),
            color: format!("style_{asset}_chat_bubble_color"),
            emblem: format!("style_{asset}_chat_bubble_emblem"),
            emblem_multiline: format!("style_{asset}_chat_bubble_emblem_multiline"),
            icon: format!("style_{asset}_icon"),
        }
    }
}

pub struct Layout {
    assets: StyleAssets,
    skin: BubbleSkin,
    notification: bool,
    lines: Vec<Line>,
    line_h: f32,
    color: u32,
    text_clip: Option<f32>,
    text_width: f32,
    pub width: f32,
    pub height: f32,
    pub bounds: [f32; 4],
}

impl Layout {
    pub fn selectable(&self) -> bool {
        !self.skin.anonymous
    }

    pub fn overlap(&self) -> [i32; 4] {
        self.skin.overlap
    }
}

impl BubblePainter<'_> {
    fn image(&mut self, asset: &str) -> Option<TexRect> {
        let bundle = &self.skins.bundle;
        self.assets.image(asset, || bundle.url(asset)).filter(|t| t.w > 0)
    }

    pub fn paint_anchored(&mut self, bubble: Bubble, anchor: Anchor, top: f32, composer: &mut Composer) -> Painted {
        let max_width = match anchor {
            Anchor::User { max_width } | Anchor::Left { max_width, .. } => max_width,
        };
        let Some(layout) = self.layout(&bubble, max_width, None) else { return Painted::default() };
        let x = match anchor {
            Anchor::User { .. } => (bubble.user_x - layout.width / 2.0).round(),
            Anchor::Left { x, .. } => x.round(),
        };
        let pointer = match anchor {
            Anchor::User { .. } => (bubble.user_x - x) as i32,
            Anchor::Left { .. } => layout.skin.pointer_margins.map_or(POINTER_LEFT, |m| m[0]),
        };
        self.draw(&layout, x, top, pointer, bubble.figure, composer)
    }

    pub fn layout(&mut self, bubble: &Bubble, max_width: f32, max_height: Option<f32>) -> Option<Layout> {
        let (asset, skin) = self.skins.style(bubble.style);
        let assets = StyleAssets::of(asset);
        let base = self.image(&assets.base)?;
        let BubbleSkin { margins: [ml, mt, mr, mb], .. } = skin;
        let whisper = bubble.kind == ChatKind::Whisper && !skin.anonymous;
        let shout = bubble.kind == ChatKind::Shout;
        let face = if whisper { italic(skin.font_face) } else { skin.font_face };
        let alpha = if whisper { WHISPER_ALPHA } else { 255 };
        let plain = Style { alpha, ..Style::new(face, scaled_size(skin.font_size, self.font_scale), skin.text_color).with_antialias(BUBBLE_ANTIALIAS) };
        let bold = Style { face: face.bold(), ..plain };
        let body = if shout { bold } else { plain };
        let label = if skin.anonymous || bubble.hide_name { String::new() } else { format!("{}: ", bubble.name) };
        let label = Run { width: self.text.width(bold, &label), text: label, style: bold };
        let inner = max_width - (ml + mr) as f32;
        let notification = self.skins.is_notification(bubble.style);
        let pieces = markup::parse(bubble.text, notification, skin.text_color);
        let lines = wrap(self.text, body, label, &pieces, inner - 2.0 * TEXT_GUTTER);
        let line_h = self.text.line_height(body).round();
        let text_width = lines.iter().map(|l| l.width).fold(0.0, f32::max);
        let text_height = lines.len() as f32 * line_h;
        let width = (text_width + (ml + mr) as f32).min(max_width).max(base.w as f32).round();
        let mut height = text_height + (mt + mb) as f32;
        let mut text_clip = None;
        if let Some(limit) = max_height {
            height = height.min(limit);
            if text_height > limit {
                text_clip = Some(limit - mb as f32);
            }
        }
        let height = height.max(base.h as f32).round();
        let color = bubble.figure.and_then(|f| self.avatar.figure.part_color(f, kind!("ch"))).unwrap_or(0);
        let mut bounds = [0.0, 0.0, width, height];
        if !skin.anonymous
            && let Some(p) = self.image(&assets.pointer)
        {
            let py = height - (base.h as f32 - skin.pointer_y as f32);
            bounds[3] = bounds[3].max(py + p.h as f32);
        }
        if let Some((tex, [ex, ey])) = self.emblem(&assets, &skin, lines.len() > 1) {
            let (ex, ey) = (ex as f32, ey as f32);
            bounds = [bounds[0].min(ex), bounds[1].min(ey), bounds[2].max(ex + tex.w as f32), bounds[3].max(ey + tex.h as f32)];
        }
        Some(Layout { assets, skin, notification, lines, line_h, color, text_clip, text_width, width, height, bounds })
    }

    fn emblem(&mut self, assets: &StyleAssets, skin: &BubbleSkin, multiline: bool) -> Option<(TexRect, [i32; 2])> {
        match (multiline, skin.emblem_multiline) {
            (true, Some(at)) => self.image(&assets.emblem_multiline).map(|t| (t, at)),
            _ => None,
        }
        .or_else(|| skin.emblem.and_then(|at| self.image(&assets.emblem).map(|t| (t, at))))
    }

    pub fn draw(
        &mut self,
        layout: &Layout,
        x: f32,
        top: f32,
        pointer_x: i32,
        figure: Option<&[FigureEntry]>,
        composer: &mut Composer,
    ) -> Painted {
        let Layout { assets, skin, notification, width, height, .. } = layout;
        let (skin, width, height) = (*skin, *width, *height);
        let (Some(base), pointer, color) = (self.image(&assets.base), self.image(&assets.pointer), self.image(&assets.color)) else {
            return Painted::default();
        };
        let BubbleSkin { margins: [ml, mt, ..], .. } = skin;
        let (x, y) = (x.round(), top.round());
        nine_slice(self.out, base, skin.slice, [x, y, width, height], 0xFFFFFF, Blend::Normal);
        if let Some(color) = color {
            nine_slice(self.out, color, skin.slice, [x, y, width, height], layout.color, Blend::Darken);
        }
        if let Some((tex, [ex, ey])) = self.emblem(assets, &skin, layout.lines.len() > 1) {
            self.out.push(Quad::sprite(tex, x + ex as f32, y + ey as f32, false));
        }
        let mut extent = height;
        let mut pointer_h = 0.0;
        if let Some(p) = pointer.filter(|_| !skin.anonymous) {
            let [left, right] = skin.pointer_margins.unwrap_or([POINTER_LEFT, POINTER_RIGHT]);
            let px = left.max((width as i32 - right).min(pointer_x)) as f32;
            let py = height - (base.h as f32 - skin.pointer_y as f32);
            extent = extent.max(py + p.h as f32);
            pointer_h = p.h as f32;
            self.out.push(Quad::sprite(p, x + px, y + py, false));
        }
        if let Some([fx, fy]) = skin.face {
            let icon = self.image(&assets.icon);
            let image = match (icon, figure) {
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
                if *notification {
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
        let first = self.out.quads.len();
        for (i, line) in layout.lines.iter().enumerate() {
            let ly = ty + TEXT_GUTTER + i as f32 * layout.line_h;
            let mut pen = tx + TEXT_GUTTER;
            for run in &line.runs {
                self.text.draw(self.out, run.style, pen, ly, &run.text);
                pen += run.width;
            }
        }
        if let Some(clip) = layout.text_clip {
            let clip = Clip::Rect { x: tx, y: ty, w: layout.text_width + TEXT_CLIP_EXTRA, h: clip };
            for q in &mut self.out.quads[first..] {
                q.clip = clip;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_width_setting_leaves_the_bubble_margin() {
        let widths = [BubbleWidth::Normal, BubbleWidth::Thin, BubbleWidth::Wide].map(max_width);
        assert_eq!(widths, [335.0, 225.0, 1985.0]);
    }

    #[test]
    fn font_size_modes_scale_and_round_like_the_reference() {
        let sizes: Vec<u16> = (0..5).map(|m| scaled_size(12, font_scale(m))).collect();
        assert_eq!(sizes, [12, 14, 16, 18, 21]);
        let heights: Vec<i32> = (0..5).map(|m| (108.0 * font_scale(m)).trunc() as i32).collect();
        assert_eq!(heights, [108, 124, 140, 162, 189]);
        assert_eq!(font_scale(9), 1.0);
    }
}
