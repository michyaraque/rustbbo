use render::{DrawList, Quad};
use ui::layout::Node;
use ui::paint::TextSpec;
use ui::skin::Rect;
use ui::spec::HtmlRun;

use super::lines::{GUTTER, draw_line, line_x, style, wrap_lines};
use crate::content::UiContent;
use crate::engine::text::{Style, TextCache};
use crate::host::Access;
use crate::windows::words::Reader;

const EDITED_SELECTION: u32 = 0x0A84FF;
const READ_SELECTION: u32 = 0x0078D7;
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
    let tint = match cache.field.access {
        Access::Edit => EDITED_SELECTION,
        Access::Read => READ_SELECTION,
    };
    cache.field.layout.selection_rects(selection.begin(), selection.end(), |r| {
        out.push(Quad::sprite(white, r.x, r.y, false).scaled(r.width, r.height.round().max(1.0)).tint(tint, alpha));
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Inked {
    pub end: usize,
    pub color: u32,
}

pub(super) fn inks(runs: &[HtmlRun], color: u32) -> Vec<Inked> {
    let (mut end, mut line) = (0, 0);
    let ink = |run: &HtmlRun| {
        end += run.text.chars().count() + run.line - line;
        line = run.line;
        Inked { end, color: run.color.unwrap_or(color) }
    };
    runs.iter().map(ink).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TextSpot {
    pub text: String,
    pub color: u32,
    pub rect: Rect,
}

pub(super) fn coloured_at(ui: &UiContent, cache: &mut TextCache, node: &Node, rect: Rect, (x, y): (i32, i32)) -> Option<TextSpot> {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = style(&spec, spec.color);
    let [left, top, right, bottom] = ui::spec::text_margins(node);
    let rect = Rect::new(rect.x + left, rect.y + top, rect.w - left - right, rect.h - top - bottom);
    let (runs, plain) = (ui::paint::html_runs(&node.caption), ui::paint::plain_html(&node.caption));
    let inks = inks(&runs, spec.color);
    let line_height = cache.line_height(style);
    let row = ((y - rect.y) as f32 - GUTTER) / line_height;
    let (start, line) = field_lines(cache, style, rect, &plain, &spec).into_iter().nth(row.floor().max(0.0) as usize).filter(|_| row >= 0.0)?;
    let (mut from, mut at) = (line_x(rect, spec.align, cache.width(style, &line)), start);
    for (piece, _) in pieces(&line, start, &inks, spec.color) {
        let width = cache.width(style, piece);
        if (from..from + width).contains(&(x as f32)) {
            let run = &runs[inks.iter().position(|ink| at < ink.end)?];
            let top = rect.y as f32 + GUTTER + row.floor() * line_height;
            let rect = Rect::new(from.round() as i32, top.round() as i32, width.ceil() as i32, line_height.round() as i32);
            return run.color.map(|color| TextSpot { text: run.text.clone(), color, rect });
        }
        from += width;
        at += piece.chars().count();
    }
    None
}

pub(super) fn pieces<'t>(line: &'t str, start: usize, inks: &[Inked], color: u32) -> Vec<(&'t str, u32)> {
    let mut pieces = Vec::new();
    let (mut rest, mut at) = (line, start);
    for ink in inks {
        let length = ink.end.saturating_sub(at);
        if length == 0 || rest.is_empty() {
            continue;
        }
        let cut = rest.char_indices().nth(length).map_or(rest.len(), |(cut, _)| cut);
        pieces.push((&rest[..cut], ink.color));
        (rest, at) = (&rest[cut..], ink.end);
    }
    if !rest.is_empty() {
        pieces.push((rest, color));
    }
    pieces
}

fn draw_inked(cache: &mut TextCache, out: &mut DrawList, style: Style, spec: &TextSpec, at: (f32, f32), pieces: Vec<(&str, u32)>) {
    let (mut x, y) = at;
    for (text, color) in pieces {
        x += draw_line(cache, out, Style { color, ..style }, spec, (x, y), text);
    }
}

pub fn read_words(ui: &UiContent, cache: &mut TextCache, out: &mut DrawList, node: &Node, rect: Rect, reader: &Reader) {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = style(&spec, spec.color);
    let [left, top, right, bottom] = ui::spec::text_margins(node);
    let rect = Rect::new(rect.x + left, rect.y + top, rect.w - left - right, rect.h - top - bottom);
    let (line_height, base) = (cache.line_height(style), node.caption.as_ptr() as usize);
    let width = if spec.wrap { rect.w as f32 - 2.0 * GUTTER } else { f32::INFINITY };
    let mut y = rect.y as f32 + GUTTER;
    for (n, line) in wrap_lines(cache, style, &node.caption, width, spec.spaces).into_iter().enumerate() {
        if n > 0 && !ui::edit::line_fits(y - rect.y as f32 - GUTTER, line_height, rect.h as f32) {
            break;
        }
        let x = line_x(rect, spec.align, cache.width(style, line));
        reader.line(cache, out, style, (x, y), (line, line.as_ptr() as usize - base));
        y += line_height;
    }
}

pub(super) fn draw_wrapped(cache: &mut TextCache, out: &mut DrawList, rect: Rect, text: &str, spec: &TextSpec, inks: &[Inked]) {
    let style = style(spec, spec.color);
    let line_height = cache.line_height(style);
    let mut y = rect.y as f32 + GUTTER;
    for (n, (start, line)) in field_lines(cache, style, rect, text, spec).into_iter().enumerate() {
        if n > 0 && !ui::edit::line_fits(y - rect.y as f32 - GUTTER, line_height, rect.h as f32) {
            break;
        }
        let x = line_x(rect, spec.align, cache.width(style, &line));
        draw_inked(cache, out, style, spec, (x, y), pieces(&line, start, inks, spec.color));
        y += line_height;
    }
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
    use super::{Inked, Node, pieces};

    #[test]
    fn each_line_takes_its_part_of_the_colours() {
        let inks = [Inked { end: 4, color: 1 }, Inked { end: 7, color: 2 }];
        assert_eq!(pieces("Usa $(ñ) ya", 0, &inks, 1), [("Usa ", 1), ("$(ñ", 2), (") ya", 1)]);
        assert_eq!(pieces("ñ) ya", 6, &inks, 1), [("ñ", 2), (") ya", 1)]);
        assert_eq!(pieces("ya", 9, &inks, 3), [("ya", 3)]);
        assert_eq!(pieces("plain", 0, &[], 3), [("plain", 3)]);
    }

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
