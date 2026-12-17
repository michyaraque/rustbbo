use avatar::compose::{Composer, Placed, Portrait, Scale};
use avatar::figure::FigureEntry;
use avatar::kind;
use proto::messages::BubbleWidth;
use render::{Blend, DrawList, Quad, TexRect};

use super::markup::{self, Look, Piece};
use crate::content::{AvatarContent, BubbleSkin, ChatSkins};
use crate::engine::assets::AssetStore;
use crate::engine::text::{Antialias, Style, TextCache};
use crate::portrait::StoreSource;
use crate::view::nine_slice;

const POINTER_LEFT: f32 = 28.0;
const POINTER_RIGHT: f32 = 15.0;
const FACE_SCALE: f32 = 0.5;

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
}

pub struct BubblePainter<'a> {
    pub skins: &'a ChatSkins,
    pub avatar: &'a AvatarContent,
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

    pub fn paint(&mut self, bubble: Bubble, top: f32, width: BubbleWidth, composer: &mut Composer, parts: &mut Vec<Placed>) -> Painted {
        self.paint_anchored(bubble, Anchor::User { max_width: max_width(width) }, top, composer, parts)
    }

    pub fn paint_anchored(
        &mut self,
        bubble: Bubble,
        anchor: Anchor,
        top: f32,
        composer: &mut Composer,
        parts: &mut Vec<Placed>,
    ) -> Painted {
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
        let body = Style::new(skin.font_face, skin.font_size, skin.text_color).with_antialias(BUBBLE_ANTIALIAS);
        let bold = Style { face: skin.font_face.bold(), ..body };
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
        if let (Some(color), Some(figure)) = (color, bubble.figure) {
            let chest = self.avatar.figure.part_color(figure, kind!("ch")).unwrap_or(0xFFFFFF);
            nine_slice(self.out, color, skin.slice, [x, y, width, height], chest, Blend::Darken);
        }
        let mut extent = height;
        if let Some(p) = pointer.filter(|_| !skin.anonymous) {
            let px = match anchor {
                Anchor::User { .. } => {
                    (bubble.user_x - x - p.w as f32 / 2.0).clamp(POINTER_LEFT, (width - POINTER_RIGHT).max(POINTER_LEFT)).round()
                }
                Anchor::Left { .. } => POINTER_LEFT,
            };
            let py = height - (base.h as f32 - skin.pointer_y as f32);
            extent = extent.max(py + p.h as f32);
            self.out.push(Quad::sprite(p, x + px, y + py, false));
        }
        if let (Some([fx, fy]), Some(figure)) = (skin.face, bubble.figure) {
            self.face(composer, parts, figure, [x + fx as f32, y + fy as f32], height);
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

    fn face(&mut self, composer: &mut Composer, parts: &mut Vec<Placed>, figure: &[FigureEntry], center: [f32; 2], height: f32) {
        let inputs = self.avatar.inputs();
        composer.compose_portrait(
            &inputs,
            &StoreSource(self.assets),
            figure,
            Portrait { scale: Scale::Large, dir: 2, head_only: true },
            parts,
        );
        if parts.is_empty() {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for p in parts.iter() {
            (x0, y0) = (x0.min(p.x), y0.min(p.y));
            (x1, y1) = (x1.max(p.x + p.frame.w as i32), y1.max(p.y + p.frame.h as i32));
        }
        let (w, full_h) = ((x1 - x0) as f32 * FACE_SCALE, (y1 - y0) as f32 * FACE_SCALE);
        let h = full_h.min(height);
        let left = (center[0] - w / 2.0).round();
        let top = (center[1] - h / 2.0).max(1.0).round() - (full_h - h);
        for p in parts.iter() {
            let Some(sheet) = self.assets.peek(self.avatar.map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(half) = HalfGrid::fit(p.x - x0, p.y - y0, p.frame.w, p.frame.h, p.mirrored) else { continue };
            let Some(tex) = sheet.sub(p.frame.x + half.tex_x, p.frame.y + half.tex_y, half.w * 2, half.h * 2) else { continue };
            let quad = Quad::sprite(tex, left + half.screen_x as f32, top + half.screen_y as f32, p.mirrored)
                .scaled(half.w as f32, half.h as f32);
            self.out.push(quad.tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HalfGrid {
    tex_x: u16,
    tex_y: u16,
    w: u16,
    h: u16,
    screen_x: i32,
    screen_y: i32,
}

impl HalfGrid {
    fn fit(rel_x: i32, rel_y: i32, w: u16, h: u16, mirrored: bool) -> Option<Self> {
        let (lead_x, lead_y) = (rel_x.rem_euclid(2) as u16, rel_y.rem_euclid(2) as u16);
        let (half_w, half_h) = (w.checked_sub(lead_x)? / 2, h.checked_sub(lead_y)? / 2);
        if half_w == 0 || half_h == 0 {
            return None;
        }
        let tex_x = if mirrored { w - lead_x - half_w * 2 } else { lead_x };
        Some(Self {
            tex_x,
            tex_y: lead_y,
            w: half_w,
            h: half_h,
            screen_x: (rel_x + lead_x as i32) / 2,
            screen_y: (rel_y + lead_y as i32) / 2,
        })
    }
}

#[cfg(test)]
mod half_grid_tests {
    use super::HalfGrid;

    #[test]
    fn parts_land_on_one_even_grid() {
        let even = HalfGrid::fit(4, 6, 10, 8, false).unwrap();
        assert_eq!((even.tex_x, even.tex_y, even.w, even.h, even.screen_x, even.screen_y), (0, 0, 5, 4, 2, 3));
        let odd = HalfGrid::fit(3, 5, 9, 7, false).unwrap();
        assert_eq!((odd.tex_x, odd.tex_y, odd.w, odd.h, odd.screen_x, odd.screen_y), (1, 1, 4, 3, 2, 3));
        let mirrored = HalfGrid::fit(3, 0, 9, 4, true).unwrap();
        assert_eq!((mirrored.tex_x, mirrored.w), (0, 4));
        assert!(HalfGrid::fit(1, 0, 1, 4, false).is_none());
    }
}
