use render::{DrawList, Quad};
use ui::paint::TextSpec;
use ui::skin::Rect;

use super::lines::{GUTTER, draw_line, line_x, style, wrap_lines};
use crate::engine::text::{Style, TextCache};

const SELECTION_COLOR: u32 = 0x0A84FF;
const SELECTION_ALPHA: f32 = 0.35;

fn field_lines<'t>(
    cache: &mut TextCache,
    style: Style,
    rect: Rect,
    text: &'t str,
    spec: &TextSpec,
) -> Vec<(usize, std::borrow::Cow<'t, str>)> {
    if !spec.multiline {
        return vec![(0, ui::wrap::single_line(text))];
    }
    let width = if spec.wrap { rect.w as f32 - 2.0 * GUTTER } else { f32::INFINITY };
    let base = text.as_ptr() as usize;
    wrap_lines(cache, style, text, width, spec.spaces)
        .into_iter()
        .map(|line| {
            let byte = (line.as_ptr() as usize).saturating_sub(base).min(text.len());
            (text[..byte].chars().count(), line.into())
        })
        .collect()
}

fn record_field(cache: &mut TextCache, style: Style, field: (f32, f32, f32, f32), lines: &[(usize, f32, std::borrow::Cow<str>)]) {
    let line_height = cache.line_height(style);
    let mut stops = std::mem::take(&mut cache.field.stops);
    let mut layout = std::mem::take(&mut cache.field.layout);
    layout.begin(field);
    let mut y = field.1 + GUTTER;
    for (start, x, line) in lines {
        cache.stops(style, line, &mut stops);
        layout.push_line(*start, *x, y, line_height, &stops);
        y += line_height;
    }
    cache.field.stops = stops;
    cache.field.layout = layout;
}

fn draw_selection_and_caret(cache: &mut TextCache, out: &mut DrawList, selection: ui::edit::Selection, color: u32) {
    let white = cache.white;
    let alpha = (SELECTION_ALPHA * 255.0).round() as u8;
    cache.field.layout.selection_rects(selection.begin(), selection.end(), |r| {
        out.push(Quad::sprite(white, r.x, r.y, false).scaled(r.width, r.height.round().max(1.0)).tint(SELECTION_COLOR, alpha));
    });
    if cache.caret_visible && cache.field.layout.shows(selection.caret) {
        let caret = cache.field.layout.caret_rect(selection.caret);
        out.push(Quad::sprite(white, caret.x, caret.y, false).scaled(1.0, caret.height.round().max(1.0)).tint(color, 255));
    }
}

pub fn draw_edited_line(cache: &mut TextCache, out: &mut DrawList, style: Style, field: (f32, f32, f32, f32), shown: &str) {
    let lines = [(0, field.0 + GUTTER, std::borrow::Cow::Borrowed(shown))];
    record_field(cache, style, field, &lines);
    cache.field.resolve(shown);
    let selection = cache.field.selection.clamp(shown.chars().count());
    cache.field.layout.scroll_to(selection.caret);
    let scroll = cache.field.layout.scroll;
    cache.draw(out, style, field.0 + GUTTER - scroll, field.1 + GUTTER, shown);
    draw_selection_and_caret(cache, out, selection, style.color);
}

pub(super) fn draw_field(cache: &mut TextCache, out: &mut DrawList, rect: Rect, text: &str, spec: &TextSpec) {
    let style = style(spec, spec.color);
    let line_height = cache.line_height(style);
    let lines: Vec<(usize, f32, std::borrow::Cow<str>)> = field_lines(cache, style, rect, text, spec)
        .into_iter()
        .map(|(start, line)| {
            let x = line_x(rect, spec.align, cache.width(style, &line));
            (start, x, line)
        })
        .collect();
    record_field(cache, style, (rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32), &lines);
    cache.field.set_rules(spec);
    cache.field.resolve(text);
    let selection = cache.field.selection.clamp(text.chars().count());
    cache.field.layout.scroll_to(selection.caret);
    let scroll = cache.field.layout.scroll;
    let first = cache.field.layout.first_visible_line();
    let mut y = rect.y as f32 + GUTTER;
    for (n, (_, x, line)) in lines.iter().skip(first).enumerate() {
        if n > 0 && !ui::edit::line_fits(y - rect.y as f32 - GUTTER, line_height, rect.h as f32) {
            break;
        }
        draw_line(cache, out, style, spec, (x - scroll, y), line);
        y += line_height;
    }
    draw_selection_and_caret(cache, out, selection, spec.color);
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    #[test]
    fn only_visible_text_fields_with_a_caret_follow_the_blink() {
        let mut input = Node { kind: "input".into(), ..Node::default() };
        input.vars.insert("caret".into(), "true".into());
        let mut root = Node { children: vec![input], ..Node::default() };
        assert!(root.shows_caret());
        root.children[0].visible = false;
        assert!(!root.shows_caret());
        root.children[0].visible = true;
        root.children[0].kind = "container".into();
        assert!(!root.shows_caret());
    }
}
