pub mod dialog;
pub mod dropdown;
pub mod droplist;
pub mod editing;
pub mod extension_panel;
pub mod field_errors;
pub mod html_labels;
pub mod html_texts;
pub mod lazy_grid;
pub mod lazy_list;
pub mod link_color;
pub mod lists;
pub mod menu;
pub mod modal;
pub mod panel;
pub mod placeholders;
pub mod reading;
pub mod rich_html;
pub mod shapes;
pub mod slices;
pub mod table;
pub mod view_panel;

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::atlas::TexRect;
use render::{Clip, DrawList, Quad};
use ui::bitmap::BitmapFit;
use ui::layout::Node;
use ui::paint::{Align, Command, Painter, Skins, TextSpec};
use ui::skin::{Rect, Skin};
use ui::style::Effect;
use ui::window::{Print, Tree};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::{self, Antialias, FontFace, Style, TextCache, Twips};

struct ThemeSkins<'a>(&'a UiContent);

impl Skins for ThemeSkins<'_> {
    fn skin(&self, asset: &str) -> Option<&Skin> {
        self.0.skins.get(asset)
    }

    fn request(&self, _: &str) {}
}

pub struct WindowPainter<'a> {
    pub ui: &'a UiContent,
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub out: &'a mut DrawList,
    pub bitmaps: &'a [(&'a str, &'a [Quad])],
    pub content: &'a [Quad],
    holes: crate::windows::placeholders::Holes,
    placeholders: bool,
}

fn channel(value: u32, shift: u32, mul: f32) -> u32 {
    ((((value >> shift) & 0xFF) as f32 * mul).round().min(255.0) as u32) << shift
}

fn push(out: &mut DrawList, quad: Quad, color: u32, effect: &Effect) {
    push_with_alpha(out, quad, color, u8::MAX, effect);
}

fn push_with_alpha(out: &mut DrawList, quad: Quad, color: u32, alpha: u8, effect: &Effect) {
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

fn fitted(tex: TexRect, dest: Rect, fit: &BitmapFit, outer: Option<Rect>, mut emit: impl FnMut(Quad)) {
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

pub(crate) fn style(spec: &TextSpec, color: u32) -> Style {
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

pub(crate) const GUTTER: f32 = 2.0;

fn line_x(rect: Rect, align: Align, width: f32) -> f32 {
    match align {
        Align::Left => rect.x as f32 + GUTTER,
        Align::Center => rect.x as f32 + ((rect.w as f32 - width - 2.0 * GUTTER) / 2.0).floor() + GUTTER,
        Align::Right => (rect.x + rect.w) as f32 - width - GUTTER,
    }
    .round()
}

fn draw_line(cache: &mut TextCache, out: &mut DrawList, style: Style, spec: &TextSpec, at: (f32, f32), text: &str) -> f32 {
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

pub(crate) fn wrap_lines<'t>(cache: &mut TextCache, style: Style, text: &'t str, width: f32) -> Vec<&'t str> {
    let mut lines = Vec::new();
    for paragraph in ui::wrap::paragraphs(text) {
        match width.is_finite() {
            true => ui::wrap::wrap_paragraph(paragraph, width.max(1.0), |s| cache.width(style, s), &mut lines),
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

fn draw_text(cache: &mut TextCache, out: &mut DrawList, rect: Rect, text: &str, spec: &TextSpec) {
    if spec.caret {
        return draw_field(cache, out, rect, text, spec);
    }
    let style = style(spec, spec.color);
    let line_height = cache.line_height(style);
    if spec.multiline {
        let mut y = rect.y as f32 + GUTTER;
        let width = if spec.wrap { rect.w as f32 - 2.0 * GUTTER } else { f32::INFINITY };
        for (n, line) in wrap_lines(cache, style, text, width).into_iter().enumerate() {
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

const SELECTION_COLOR: u32 = 0x0A84FF;
const SELECTION_ALPHA: f32 = 0.35;

fn field_lines<'t>(cache: &mut TextCache, style: Style, rect: Rect, text: &'t str, spec: &TextSpec) -> Vec<(usize, std::borrow::Cow<'t, str>)> {
    if !spec.multiline {
        return vec![(0, ui::wrap::single_line(text))];
    }
    let width = if spec.wrap { rect.w as f32 - 2.0 * GUTTER } else { f32::INFINITY };
    let base = text.as_ptr() as usize;
    wrap_lines(cache, style, text, width)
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

fn draw_field(cache: &mut TextCache, out: &mut DrawList, rect: Rect, text: &str, spec: &TextSpec) {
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

fn draw_html(cache: &mut TextCache, out: &mut DrawList, rect: Rect, html: &str, spec: &TextSpec) {
    let runs = ui::paint::html_runs(html);
    let base = style(spec, spec.color);
    let line_height = cache.line_height(base);
    let run_style = |r: &ui::paint::HtmlRun| Style {
        face: FontFace::of(spec.face, spec.bold || r.bold, spec.italic),
        color: r.color.unwrap_or(spec.color),
        ..base
    };
    let lines = runs.last().map_or(0, |r| r.line + 1);
    let mut y = rect.y as f32 + GUTTER;
    for line in 0..lines {
        if !spec.multiline && line > 0 {
            break;
        }
        let width: f32 = runs.iter().filter(|r| r.line == line).map(|r| cache.width(run_style(r), &r.text)).sum();
        let mut x = line_x(rect, spec.align, width);
        for r in runs.iter().filter(|r| r.line == line) {
            x += draw_line(cache, out, run_style(r), spec, (x, y), &r.text);
        }
        y += line_height;
    }
}

const DROP_ITEM: &str = "dropmenu_item";

pub fn drop_list(
    ui: &UiContent,
    text: &mut TextCache,
    menu: &Node,
    at: Rect,
    selected: Option<usize>,
    desktop: (i32, i32),
) -> ui::window::Window {
    let size = ui.templates.layout_size(&ui.theme.descriptions, DROP_ITEM, menu.style).unwrap_or_default();
    let items = menu
        .items
        .iter()
        .enumerate()
        .map(|(i, caption)| {
            let mut item = Node {
                kind: DROP_ITEM.into(),
                name: ui::dropmenu::item_name(i).into(),
                rect: Rect::new(0, 0, size.w, size.h),
                params: ui::param::INPUT_PROCESSOR | ui::param::EXPAND_TO_CHILDREN,
                style: menu.style,
                caption: ui::dropmenu::item_text(caption),
                ..Node::default()
            };
            ui::expand::expand(&mut item, &ui.theme.descriptions, &ui.templates);
            let mut window = ui::window::Window::new(item);
            autosize(&mut window, ui, text);
            window.root.into_node()
        })
        .collect();
    let mut view = Node {
        kind: menu.kind.clone(),
        rect: at,
        params: ui::param::EXPAND_TO_CHILDREN,
        style: menu.style,
        color: menu.color,
        ..Node::default()
    };
    ui::expand::expand(&mut view, &ui.theme.descriptions, &ui.templates);
    ui::dropmenu::expand_view(&mut view, items, selected, Rect::new(0, 0, desktop.0, desktop.1));
    let origin = (view.rect.x, view.rect.y);
    view.rect.x = 0;
    view.rect.y = 0;
    let mut window = ui::window::Window::new(view).in_context(ui::window::Context::Popups);
    window.origin = origin;
    window.arrange();
    window
}

pub fn text_height(ui: &UiContent, cache: &mut TextCache, node: &Node) -> i32 {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = style(&spec, 0);
    let [left, _, right, _] = ui::spec::text_margins(node);
    let width = (node.rect.w - left - right) as f32 - 2.0 * GUTTER;
    let lines = match (spec.wrap, spec.multiline) {
        (true, _) => wrap_lines(cache, style, &node.caption, width).len(),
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

pub fn autosize(window: &mut ui::window::Window, ui: &UiContent, text: &mut TextCache) {
    let mut fonts = AHasher::default();
    (ui as *const UiContent as usize, text.epoch()).hash(&mut fonts);
    window.autosize(&ui.theme.text, fonts.finish(), &mut |caption, spec, wrap| {
        let style = style(spec, 0);
        let line = text.line_height(style);
        match wrap {
            Some(width) => (width, (wrap_lines(text, style, caption, width as f32).len() as f32 * line).round() as i32),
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

impl<'a> WindowPainter<'a> {
    pub fn new(ui: &'a UiContent, assets: &'a mut AssetStore, text: &'a mut TextCache, out: &'a mut DrawList) -> Self {
        Self { ui, assets, text, out, bitmaps: &[], content: &[], holes: Default::default(), placeholders: true }
    }

    pub fn with_bitmaps(mut self, bitmaps: &'a [(&'a str, &'a [Quad])]) -> Self {
        self.bitmaps = bitmaps;
        self
    }

    pub fn without_placeholders(mut self) -> Self {
        self.placeholders = false;
        self
    }

    pub fn with_content(mut self, content: &'a [Quad]) -> Self {
        self.content = content;
        self
    }

    pub fn window(&mut self, window: &mut ui::window::Window, frame: &mut ui::window::Frame) {
        window.keep_inside(frame.desktop);
        window.pointer(frame);
        if window.visible {
            let start = self.out.quads.len();
            self.holes.enabled = self.placeholders && frame.placeholder.pulse.is_some();
            self.retained(Slot::Window(window.id()), &window.root, window.root.print(), window.origin);
            let now = frame.time;
            if self.holes.reveal(self.out, &mut frame.placeholder, now) {
                self.out.retained.forget(Slot::Window(window.id()).id());
            }
            self.out.quads.extend_from_slice(self.content);
            window.claim(frame, start..self.out.quads.len());
            if let Some(hint) = frame.tips.shown(window.id(), frame.time).cloned() {
                self.tool_tip(&hint, window.context, frame);
            }
        }
    }

    fn tool_tip(&mut self, hint: &ui::tooltip::Hint, context: ui::window::Context, frame: &mut ui::window::Frame) {
        let ui = self.ui;
        let text = &mut *self.text;
        let tip = frame.tips.window.get_or_insert_with(|| {
            let node = hint.node(&ui.theme.descriptions, &ui.templates);
            let mut window = ui::window::Window::new(node).in_context(context);
            autosize(&mut window, ui, text);
            window
        });
        ui::tooltip::place(tip, frame.mouse, frame.desktop);
        let start = self.out.quads.len();
        self.retained(Slot::Window(tip.id()), &tip.root, tip.root.print(), tip.origin);
        let (id, quads) = (tip.id(), start..self.out.quads.len());
        let tip = frame.tips.window.take();
        if let Some(tip) = &tip {
            tip.claim(frame, quads);
        }
        frame.tips.window = tip;
        frame.activate(id);
    }

    pub fn passive(&mut self, window: &ui::window::Window, frame: &mut ui::window::Frame) {
        if window.visible {
            let start = self.out.quads.len();
            self.holes.enabled = self.placeholders && frame.placeholder.pulse.is_some();
            self.retained(Slot::Window(window.id()), &window.root, window.root.print(), window.origin);
            let now = frame.time;
            if self.holes.reveal(self.out, &mut frame.placeholder, now) {
                self.out.retained.forget(Slot::Window(window.id()).id());
            }
            frame.claim_window(window.id(), window.context, Rect::default(), None, start..self.out.quads.len());
        }
    }

    pub fn paint_tree(&mut self, root: &Tree, origin: (i32, i32)) {
        self.retained(Slot::Node(&**root as *const Node as usize), root, root.print(), origin);
    }

    pub fn paint(&mut self, root: &Node, origin: (i32, i32)) {
        let mut print = AHasher::default();
        root.fingerprint(&mut print);
        let print = Print { content: print.finish(), caret: root.shows_caret() };
        self.retained(Slot::Node(root as *const Node as usize), root, print, origin);
    }

    fn key(&self, slot: u64, print: Print, origin: (i32, i32)) -> u64 {
        let mut h = AHasher::default();
        (slot, origin, self.ui as *const UiContent as usize, self.text.white, self.text.epoch(), self.assets.epoch()).hash(&mut h);
        print.content.hash(&mut h);
        for (name, quads) in self.bitmaps {
            (name, quads.len()).hash(&mut h);
            for q in *quads {
                q.fingerprint(&mut h);
            }
        }
        if print.caret {
            self.text.caret_visible.hash(&mut h);
            self.text.field.fingerprint(&mut h);
        }
        h.finish()
    }

    fn retained(&mut self, slot: Slot, root: &Node, print: Print, origin: (i32, i32)) {
        let slot = slot.id();
        let key = self.key(slot, print, origin);
        if self.out.retained.replay(slot, key, &mut self.out.quads) {
            return;
        }
        let start = self.out.quads.len();
        let complete = self.draw(root, origin);
        let painted = &self.out.quads[start..];
        if complete && self.holes.is_empty() && painted.iter().all(settled) {
            self.out.retained.store(slot, key, painted);
        } else {
            self.out.retained.forget(slot);
        }
    }

    fn draw(&mut self, root: &Node, origin: (i32, i32)) -> bool {
        let mut wanted_images = Vec::new();
        {
            let skins = ThemeSkins(self.ui);
            let mut commands = Vec::new();
            Painter::new(&self.ui.theme, &skins).with_skeletons(self.holes.enabled).paint(root, origin, &mut commands);
            let mut clip = None;
            for c in commands {
                let start = self.out.quads.len();
                match c {
                    Command::Clip(rect) => clip = rect,
                    Command::Bitmap { name, dest, effect } => {
                        if let Some(&(_, quads)) = self.bitmaps.iter().find(|(n, _)| *n == name) {
                            if quads.iter().any(|q| q.tex.page == crate::engine::compose::PENDING_PAGE) {
                                self.holes.dig(self.out, self.text.white, dest, crate::windows::placeholders::key(name));
                            }
                            for q in quads {
                                let color = u32::from_be_bytes([0, q.color[0], q.color[1], q.color[2]]);
                                push_with_alpha(
                                    self.out,
                                    q.translated(dest.x as f32, dest.y as f32),
                                    color,
                                    q.color[3],
                                    &Effect { etching: None, ..effect },
                                );
                            }
                        }
                    }
                    Command::Image { asset, source, dest, tiled, fit, greyscale, color, effect } => {
                        let sprite = if source.is_none() { self.ui.sprite(asset) } else { None };
                        let asset = sprite.map_or(asset, |sprite| &*sprite.sheet);
                        let Some(sheet) = self.assets.peek_image(asset) else {
                            if !self.assets.is_failed(asset) {
                                self.holes.dig(self.out, self.text.white, dest, crate::windows::placeholders::key(asset));
                            }
                            wanted_images.push(asset.to_string());
                            continue;
                        };
                        let tex = match source.or(sprite.map(|sprite| sprite.area)) {
                            Some(r) => sheet.sub(r.x as u16, r.y as u16, r.w as u16, r.h as u16),
                            None => Some(sheet),
                        };
                        let Some(tex) = tex else { continue };
                        let drawn = self.out.quads.len();
                        let color = color.unwrap_or(0xFFFFFF);
                        let finish = |q: Quad| if greyscale { q.greyscale() } else { q };
                        match (source, fit) {
                            (None, Some(fit)) => fitted(tex, dest, &fit, clip, |q| push(self.out, finish(q), color, &effect)),
                            _ => {
                                let mut q = Quad::sprite(tex, dest.x as f32, dest.y as f32, false).scaled(dest.w as f32, dest.h as f32);
                                if tiled {
                                    q.repeat = [dest.w as f32 / tex.w.max(1) as f32, dest.h as f32 / tex.h.max(1) as f32];
                                }
                                push(self.out, finish(q), color, &effect);
                            }
                        }
                        self.holes.shown(drawn..self.out.quads.len(), crate::windows::placeholders::key(asset));
                    }
                    Command::Skeleton { rect, line } => self.holes.lines(self.out, self.text.white, rect, line),
                    Command::Fill { rect, color, effect } => {
                        let quad = Quad::sprite(self.text.white, rect.x as f32, rect.y as f32, false).scaled(rect.w as f32, rect.h as f32);
                        push(self.out, quad, color, &effect);
                    }
                    Command::Html { rect, html, spec } => {
                        let start = self.out.quads.len();
                        draw_html(self.text, self.out, rect, html, &spec);
                        if spec.alpha < 1.0 {
                            for q in &mut self.out.quads[start..] {
                                q.color[3] = (q.color[3] as f32 * spec.alpha).round() as u8;
                            }
                        }
                    }
                    Command::Text { rect, text, spec } => {
                        let start = self.out.quads.len();
                        draw_text(self.text, self.out, rect, &text, &spec);
                        if spec.alpha < 1.0 {
                            for q in &mut self.out.quads[start..] {
                                q.color[3] = (q.color[3] as f32 * spec.alpha).round() as u8;
                            }
                        }
                    }
                }
                if let Some(r) = clip {
                    let rect = Clip::Rect { x: r.x as f32, y: r.y as f32, w: r.w as f32, h: r.h as f32 };
                    for q in self.out.quads[start..].iter_mut().filter(|q| q.clip == Clip::None) {
                        q.clip = rect;
                    }
                }
            }
        }
        let assets = &*self.assets;
        let complete = wanted_images.iter().all(|asset| assets.is_failed(asset));
        let ui = self.ui;
        for asset in wanted_images {
            self.assets.request_image(&asset, || ui.url(&asset));
        }
        complete
    }
}

#[derive(Debug, Clone, Copy, Hash)]
enum Slot {
    Window(ui::window::WindowId),
    Node(usize),
}

impl Slot {
    fn id(self) -> u64 {
        let mut h = AHasher::default();
        self.hash(&mut h);
        h.finish()
    }
}

fn settled(q: &Quad) -> bool {
    q.filter.is_none() && q.tex.page != text::PENDING_PAGE && q.tex.page != crate::engine::compose::PENDING_PAGE
}

const DISABLED_BLEND: f32 = 0.5;
const ENABLEABLE: [&str; 9] = [
    "button",
    "button_thick",
    "button_group_left",
    "button_group_center",
    "button_group_right",
    "dropmenu_item",
    "droplist_item",
    "selectable_button",
    "tooltip",
];
const CONTAINERS: [&str; 11] = [
    "container",
    "border",
    "background",
    "frame",
    "header",
    "region",
    "boxsizer",
    "shape",
    "activator",
    "tab_container_button",
    "container_button",
];
const SELECTORS: [&str; 2] = ["selector", "selector_list"];

fn blend_tag(node: &mut Node) -> f32 {
    if let Some(b) = node.tags.iter().find_map(|t| t.strip_prefix("BLEND=").and_then(|v| v.parse().ok())) {
        return b;
    }
    let blend = node.blend;
    node.tags.push(format!("BLEND={blend}").into());
    blend
}

const CHOSEN: &str = "CHOSEN";
const CHOICES: [&str; 2] = ["checkbox", "radiobutton"];

fn mark_chosen(node: &mut Node) {
    if node.state == ui::skin::State::Selected && CHOICES.contains(&&*node.kind) {
        node.tags.push(CHOSEN.into());
    }
    node.children.iter_mut().for_each(mark_chosen);
}

fn restore_chosen(node: &mut Node) {
    if node.has_tag(CHOSEN) {
        node.tags.retain(|t| &**t != CHOSEN);
        node.state = ui::skin::State::Selected;
    }
    node.children.iter_mut().for_each(restore_chosen);
}

pub fn disable_choices(node: &mut Node, disabled: bool) {
    mark_chosen(node);
    disable_section(node, disabled);
    restore_chosen(node);
}

pub fn disable_section(node: &mut Node, disabled: bool) {
    disable_with(node, disabled, DISABLED_BLEND);
}

pub fn disable_section_by(node: &mut Node, disabled: bool, factor: f32) {
    disable_with(node, disabled, factor);
}

fn disable_with(node: &mut Node, disabled: bool, factor: f32) {
    if node.has_tag("DO_NOT_DISABLE") {
        return;
    }
    let base = blend_tag(node);
    let blend = if disabled && node.has_tag("INVIS_ON_DISABLE") {
        0.0
    } else if disabled {
        base * factor
    } else {
        base
    };
    let icon = node.has_tag("#icon");
    let own_context = node.params & ui::param::PARENT_CONTEXT == 0;
    let kind = &*node.kind;
    if !ENABLEABLE.contains(&kind) {
        let list = kind.starts_with("itemlist") || kind.starts_with("itemgrid");
        if CONTAINERS.contains(&kind) || list || SELECTORS.contains(&kind) {
            let child_factor = if own_context { 1.0 } else { factor };
            for c in &mut node.children {
                disable_with(c, disabled, child_factor);
            }
            if matches!(kind, "border" | "background") || own_context {
                node.blend = blend;
            }
        } else if !icon {
            node.blend = blend;
        }
    }
    node.state = if disabled { ui::skin::State::Disabled } else { ui::skin::State::Default };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_choices_still_show_what_was_chosen() {
        let checkbox = |state| Node { kind: "checkbox".into(), state, ..Node::default() };
        let mut list = Node { children: vec![checkbox(ui::skin::State::Selected), checkbox(ui::skin::State::Default)], ..Node::default() };
        disable_choices(&mut list, true);
        assert_eq!(list.children[0].state, ui::skin::State::Selected);
        assert_eq!(list.children[1].state, ui::skin::State::Disabled);
        assert!(list.children.iter().all(|c| c.blend == 1.0 && c.tags.iter().all(|t| &**t != CHOSEN)));
    }

    #[test]
    fn overflowing_text_ends_with_its_mark() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(shortened("short".into(), "...", 5.0, width), "short");
        assert_eq!(shortened("a longer name".into(), "...", 8.0, width), "a lon...");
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

    #[test]
    fn pending_and_filtered_quads_are_never_retained() {
        let quad = Quad::sprite(TexRect::default(), 0.0, 0.0, false);
        assert!(settled(&quad));
        let pending = |page| Quad::sprite(TexRect { page, ..TexRect::default() }, 0.0, 0.0, false);
        assert!(!settled(&pending(text::PENDING_PAGE)));
        assert!(!settled(&pending(crate::engine::compose::PENDING_PAGE)));
        let mut list = DrawList::default();
        let filter = list.filter(&render::Filter { before: None, glow: None, after: [None; render::filter::MAX_AFTER] });
        assert!(!settled(&quad.filter(Some(filter))));
    }
}
