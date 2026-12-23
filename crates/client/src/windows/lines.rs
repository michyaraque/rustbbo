use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::atlas::TexRect;
use render::{Clip, DrawList, Quad};
use ui::bitmap::BitmapFit;
use ui::layout::Node;
use ui::paint::{Align, TextSpec};
use ui::skin::Rect;
use ui::style::Effect;
use ui::wrap::Spaces;

use super::fields::draw_field;
use crate::content::UiContent;
use crate::engine::text::{self, Antialias, FontFace, Style, TextCache, Twips};

fn channel(value: u32, shift: u32, mul: f32) -> u32 {
    ((((value >> shift) & 0xFF) as f32 * mul).round().min(255.0) as u32) << shift
}

pub(super) fn push(out: &mut DrawList, quad: Quad, color: u32, effect: &Effect) {
    push_with_alpha(out, quad, color, u8::MAX, effect);
}

pub(super) fn push_with_alpha(out: &mut DrawList, quad: Quad, color: u32, alpha: u8, effect: &Effect) {
    if let Some(e) = effect.etching {
        let alpha = ((e.argb >> 24) as f32 * effect.mul[3] * alpha as f32 / 255.0).round() as u8;
        let mut shadow = quad.tint(0, alpha).brighten(e.argb & 0xFF_FFFF);
        shadow.origin = [quad.origin[0] + e.dx as f32, quad.origin[1] + e.dy as f32];
        out.push(shadow);
    }
    let rgb = channel(color, 16, effect.mul[0]) | channel(color, 8, effect.mul[1]) | channel(color, 0, effect.mul[2]);
    let [r, g, b] = effect.add;
    out.push(quad.tint(rgb, (alpha as f32 * effect.mul[3]).round() as u8).brighten(u32::from_be_bytes([0, r, g, b])));
}

pub(super) fn fitted(tex: TexRect, dest: Rect, fit: &BitmapFit, outer: Option<Rect>, mut emit: impl FnMut(Quad)) {
    let Some(p) = fit.place((tex.w as u32, tex.h as u32), dest) else { return };
    let c = outer.map_or(p.clip, |o| o.intersect(p.clip));
    let clip = Clip::Rect { x: c.x as f32, y: c.y as f32, w: c.w as f32, h: c.h as f32 };
    for (x, y) in p.tiles() {
        let mut quad = Quad::sprite(tex, x, y, p.mirror[0]).scaled(p.w, p.h);
        if p.mirror[1] {
            quad.repeat[1] = -1.0;
        }
        turn(&mut quad, p.quarter_turns);
        emit(quad.clip(clip));
    }
}

fn turn(quad: &mut Quad, quarters: u8) {
    let negated = |[x, y]: [f32; 2]| [-x, -y];
    for _ in 0..quarters {
        let (across, down) = (quad.axis_x, quad.axis_y);
        quad.origin = [quad.origin[0] + across[0], quad.origin[1] + across[1]];
        (quad.axis_x, quad.axis_y) = (down, negated(across));
    }
}

pub fn css_style(style: &ui::text::TextStyle, color: u32) -> Style {
    let r = style.rendering;
    Style {
        antialias: Antialias::Advanced { sharpness: r.sharpness, thickness: r.thickness },
        kerning: style.kerning,
        ..Style::new(FontFace::of(&style.face, style.bold, style.italic), style.size, color)
    }
}

pub fn style(spec: &TextSpec, color: u32) -> Style {
    let r = spec.rendering;
    let antialias = match r.antialias {
        ui::text::AntiAlias::Normal => Antialias::Normal,
        ui::text::AntiAlias::Advanced => Antialias::Advanced { sharpness: r.sharpness, thickness: r.thickness },
    };
    let align = match spec.field_align {
        Align::Left => text::Align::Left,
        Align::Center => text::Align::Center,
        Align::Right => text::Align::Right,
    };
    Style {
        antialias,
        align,
        kerning: spec.kerning,
        letter_spacing: Twips::of_pixels(spec.letter_spacing),
        leading: spec.leading,
        ..Style::new(FontFace::of(spec.face, spec.bold, spec.italic), spec.size, color)
    }
}

pub const GUTTER: f32 = 2.0;

pub(super) fn line_x(rect: Rect, align: Align, width: f32) -> f32 {
    match align {
        Align::Left => rect.x as f32 + GUTTER,
        Align::Center => rect.x as f32 + ((rect.w as f32 - width - 2.0 * GUTTER) / 2.0).floor() + GUTTER,
        Align::Right => (rect.x + rect.w) as f32 - width - GUTTER,
    }
    .round()
}

pub(super) fn draw_line(cache: &mut TextCache, out: &mut DrawList, style: Style, spec: &TextSpec, at: (f32, f32), text: &str) -> f32 {
    let (x, y) = at;
    if let Some(e) = spec.etching {
        let shadow = Style { alpha: (e.argb >> 24) as u8, color: e.argb & 0xFF_FFFF, ..style };
        cache.draw(out, shadow, x + e.dx as f32, y + e.dy as f32, text);
    }
    let width = cache.draw(out, style, x, y, text);
    if spec.underline {
        cache.underline(out, style, x, y, width);
    }
    width
}

pub fn wrap_lines<'t>(cache: &mut TextCache, style: Style, text: &'t str, width: f32, spaces: Spaces) -> Vec<&'t str> {
    let mut lines = Vec::new();
    for paragraph in ui::wrap::paragraphs(text) {
        match width.is_finite() {
            true => ui::wrap::wrap_paragraph(paragraph, width.max(1.0), spaces, |s| cache.width(style, s), &mut lines),
            false => lines.push(paragraph),
        }
    }
    lines
}

fn shortened<'t>(text: Cow<'t, str>, mark: &str, limit: f32, mut width: impl FnMut(&str) -> f32) -> Cow<'t, str> {
    if width(&text) <= limit {
        return text;
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let fitting = ends.iter().rposition(|&end| width(&text[..end]) <= limit).unwrap_or(0);
    ends[..fitting].iter().rev().map(|&end| format!("{}{mark}", &text[..end])).find(|short| width(short) <= limit).map_or(text, Cow::Owned)
}

pub(super) fn draw_text(cache: &mut TextCache, out: &mut DrawList, rect: Rect, text: &str, spec: &TextSpec) {
    if spec.caret {
        return draw_field(cache, out, rect, text, spec);
    }
    let style = style(spec, spec.color);
    let line_height = cache.line_height(style);
    if spec.multiline {
        let mut y = rect.y as f32 + GUTTER;
        let width = if spec.wrap { rect.w as f32 - 2.0 * GUTTER } else { f32::INFINITY };
        for (n, line) in wrap_lines(cache, style, text, width, spec.spaces).into_iter().enumerate() {
            if n > 0 && !ui::edit::line_fits(y - rect.y as f32 - GUTTER, line_height, rect.h as f32) {
                break;
            }
            let x = line_x(rect, spec.align, cache.width(style, line));
            draw_line(cache, out, style, spec, (x, y), line);
            y += line_height;
        }
        return;
    }
    let mut text = ui::wrap::single_line(text);
    if let Some(mark) = spec.overflow {
        text = shortened(text, mark, rect.w as f32, |s| cache.width(style, s));
    }
    let width = cache.width(style, &text);
    let x = line_x(rect, spec.align, width);
    draw_line(cache, out, style, spec, (x, rect.y as f32 + GUTTER), &text);
}

pub fn text_height(ui: &UiContent, cache: &mut TextCache, node: &Node) -> i32 {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = style(&spec, 0);
    let [left, _, right, _] = ui::spec::text_margins(node);
    let width = (node.rect.w - left - right) as f32 - 2.0 * GUTTER;
    let lines = match (spec.wrap, spec.multiline) {
        (true, _) => wrap_lines(cache, style, &node.caption, width, spec.spaces).len(),
        (false, true) => ui::wrap::paragraphs(&node.caption).count(),
        (false, false) => 1,
    };
    (lines as f32 * cache.line_height(style)).round() as i32
}

pub fn widest_line(ui: &UiContent, cache: &mut TextCache, node: &Node) -> f32 {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = style(&spec, 0);
    ui::wrap::paragraphs(&node.caption).map(|line| cache.width(style, line)).fold(0.0, f32::max)
}

pub fn text_width(ui: &UiContent, cache: &mut TextCache, node: &Node) -> i32 {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    cache.width(style(&spec, 0), &node.caption).round() as i32
}

/// The text of a node, cut with three dots when it is wider than this.
pub fn text_within(ui: &UiContent, cache: &mut TextCache, node: &Node, width: i32) -> String {
    let style = style(&ui::paint::text_spec(node, &ui.theme.text), 0);
    shortened(node.caption.as_str().into(), "...", width as f32, |text| cache.width(style, text)).into_owned()
}

pub fn fitting_width(ui: &UiContent, cache: &mut TextCache, node: &Node) -> i32 {
    let [left, _, right, _] = ui::spec::text_margins(node);
    text_width(ui, cache, node) + left + right + 2 * GUTTER as i32
}

pub fn autosize(window: &mut ui::window::Window, ui: &UiContent, text: &mut TextCache) {
    let mut fonts = AHasher::default();
    (ui as *const UiContent as usize, text.epoch()).hash(&mut fonts);
    window.autosize(&ui.theme.text, fonts.finish(), &mut |caption, spec, wrap| {
        let style = style(spec, 0);
        let line = text.line_height(style);
        match wrap {
            Some(width) => (width, (wrap_lines(text, style, caption, width as f32, spec.spaces).len() as f32 * line).round() as i32),
            None if spec.multiline => {
                let (mut widest, mut lines) = (0.0f32, 0);
                for paragraph in ui::wrap::paragraphs(caption) {
                    widest = widest.max(text.width(style, paragraph));
                    lines += 1;
                }
                (widest.round() as i32, (lines as f32 * line).round() as i32)
            }
            None => (text.width(style, &ui::wrap::single_line(caption)).round() as i32, line.round() as i32),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflowing_text_ends_with_its_mark() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(shortened("short".into(), "...", 5.0, width), "short");
        assert_eq!(shortened("a longer name".into(), "...", 8.0, width), "a lon...");
    }
}
