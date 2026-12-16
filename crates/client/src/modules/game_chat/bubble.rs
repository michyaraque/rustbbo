use avatar::compose::{AssetSource, Composer, Inputs, Placed, Scale};
use avatar::figure::FigureEntry;
use avatar::kind;
use render::{Blend, DrawList, Quad, TexRect};

use crate::content::{AvatarContent, BubbleSkin, ChatSkins};
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::view::nine_slice;

const MAX_WIDTH: f32 = 300.0 - 15.0;
const POINTER_LEFT: f32 = 28.0;
const POINTER_RIGHT: f32 = 15.0;
const FACE_SCALE: f32 = 0.5;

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

struct StoreSource<'a>(&'a AssetStore);

impl AssetSource for StoreSource<'_> {
    fn frame(&self, library: &str, asset: &str) -> Option<assets::library::AssetFrame> {
        self.0.peek(library)?.library.asset(asset).copied()
    }
}

fn wrap(text: &mut TextCache, style: Style, first_indent: f32, words: &str, width: f32) -> Vec<(String, f32)> {
    let mut lines: Vec<(String, f32)> = vec![(String::new(), first_indent)];
    let space = text.width(style, " ");
    for word in words.split(' ') {
        let w = text.width(style, word);
        let (line, used) = lines.last_mut().expect("one line");
        let extra = if line.is_empty() { w } else { space + w };
        if *used + extra > width && !line.is_empty() {
            lines.push((word.to_string(), w));
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            *used += extra;
        }
    }
    lines
}

impl BubblePainter<'_> {
    fn image(&mut self, asset: &str) -> Option<TexRect> {
        let bundle = &self.skins.bundle;
        self.assets.image(asset, || bundle.url(asset)).filter(|t| t.w > 0)
    }

    pub fn paint(&mut self, bubble: Bubble, top: f32, composer: &mut Composer, parts: &mut Vec<Placed>) -> f32 {
        let (asset, skin) = self.skins.style(bubble.style);
        let (Some(base), pointer, color) = (
            self.image(&format!("style_{asset}_chat_bubble_base")),
            self.image(&format!("style_{asset}_chat_bubble_pointer")),
            self.image(&format!("style_{asset}_chat_bubble_color")),
        ) else {
            return 0.0;
        };
        let BubbleSkin { margins: [ml, mt, mr, mb], .. } = skin;
        let body = Style::new(FontFace::Ubuntu, skin.font_size, skin.text_color);
        let bold = Style { face: FontFace::UbuntuBold, ..body };
        let label = format!("{}: ", bubble.name);
        let label_w = self.text.width(bold, &label);
        let inner = MAX_WIDTH - (ml + mr) as f32;
        let lines = wrap(self.text, body, label_w, bubble.text, inner);
        let line_h = self.text.line_height(body).round();
        let text_w = lines.iter().map(|l| l.1).fold(0.0, f32::max);
        let width = (text_w + (ml + mr) as f32).min(MAX_WIDTH).max(base.w as f32).round();
        let height = (lines.len() as f32 * line_h + (mt + mb) as f32).max(base.h as f32).round();
        let x = (bubble.user_x - width / 2.0).round();
        let y = top.round();
        nine_slice(self.out, base, skin.slice, [x, y, width, height], 0xFFFFFF, Blend::Normal);
        if let (Some(color), Some(figure)) = (color, bubble.figure) {
            let chest = self.avatar.figure.part_color(figure, kind!("ch")).unwrap_or(0xFFFFFF);
            nine_slice(self.out, color, skin.slice, [x, y, width, height], chest, Blend::Darken);
        }
        if let Some(p) = pointer {
            let px = (bubble.user_x - x - p.w as f32 / 2.0).clamp(POINTER_LEFT, (width - POINTER_RIGHT).max(POINTER_LEFT)).round();
            let py = height - (base.h as f32 - skin.pointer_y as f32);
            self.out.push(Quad::sprite(p, x + px, y + py, false));
        }
        if let (Some([fx, fy]), Some(figure)) = (skin.face, bubble.figure) {
            self.face(composer, parts, figure, [x + fx as f32, y + fy as f32], height);
        }
        let (tx, ty) = (x + ml as f32, y + mt as f32);
        for (i, (line, _)) in lines.iter().enumerate() {
            let ly = ty + i as f32 * line_h;
            let pen = if i == 0 { self.text.draw(self.out, bold, tx, ly, &label) } else { 0.0 };
            self.text.draw(self.out, body, tx + pen, ly, line);
        }
        height
    }

    fn face(&mut self, composer: &mut Composer, parts: &mut Vec<Placed>, figure: &[FigureEntry], center: [f32; 2], height: f32) {
        let inputs = Inputs { data: &self.avatar.figure, map: &self.avatar.map, animations: &self.avatar.animations };
        composer.compose_head(&inputs, &StoreSource(self.assets), figure, Scale::Large, parts);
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
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let (x, y) = (left + ((p.x - x0) as f32 * FACE_SCALE).floor(), top + ((p.y - y0) as f32 * FACE_SCALE).floor());
            let quad = Quad::sprite(tex, x, y, p.mirrored)
                .scaled((p.frame.w as f32 * FACE_SCALE).round(), (p.frame.h as f32 * FACE_SCALE).round());
            self.out.push(quad.tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
    }
}
