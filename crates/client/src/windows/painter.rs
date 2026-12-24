use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::{Clip, DrawList, Filter, Quad};
use ui::layout::Node;
use ui::paint::{Command, Painter, Skins};
use ui::skin::{Rect, Skin};
use ui::style::Effect;
use ui::window::{Look, Print, Tree};

use super::words::{MarkedText, Reader, Surface, marked_texts, reading_of};
use super::{draw_html, read_words};
use super::lines::{autosize, draw_text, fitted, push, push_with_alpha};
use super::repaint::{Colors, is_framed};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::{self, TextCache};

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
    filters: &'a [Filter],
    pub content: &'a [Quad],
    holes: crate::windows::placeholders::Holes,
    placeholders: bool,
    colors: Colors,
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

const OPAQUE: u32 = 100;

pub fn fade(quads: &mut [Quad], transparency: u8) {
    if transparency == 0 {
        return;
    }
    let left = OPAQUE.saturating_sub(u32::from(transparency));
    for quad in quads {
        quad.color[3] = (u32::from(quad.color[3]) * left / OPAQUE) as u8;
    }
}

fn area(r: Rect) -> Clip {
    Clip::Rect { x: r.x as f32, y: r.y as f32, w: r.w as f32, h: r.h as f32 }
}

fn settled(q: &Quad) -> bool {
    q.filter.is_none() && q.tex.page != text::PENDING_PAGE && q.tex.page != crate::engine::compose::PENDING_PAGE
}

impl<'a> WindowPainter<'a> {
    pub fn new(ui: &'a UiContent, assets: &'a mut AssetStore, text: &'a mut TextCache, out: &'a mut DrawList) -> Self {
        Self { ui, assets, text, out, bitmaps: &[], filters: &[], content: &[], holes: Default::default(), placeholders: true, colors: Colors::default() }
    }

    pub fn with_bitmaps(mut self, bitmaps: &'a [(&'a str, &'a [Quad])]) -> Self {
        self.bitmaps = bitmaps;
        self
    }

    pub fn with_filters(mut self, filters: &'a [Filter]) -> Self {
        self.filters = filters;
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
        if window.visible && window.reword(&frame.wording) {
            autosize(window, self.ui, self.text);
        }
        window.keep_inside(frame.desktop);
        window.pointer(frame);
        if window.visible {
            let start = self.out.quads.len();
            self.holes.enabled = self.placeholders && frame.placeholder.pulse.is_some();
            frame.roll.note(window.id(), &window.root);
            let look = if is_framed(&window.root) { frame.look } else { Look::default() };
            self.colors = Colors { frame: look.color, header: frame.header };
            self.retained(Slot::Window(window.id()), &window.root, window.root.print(), window.origin);
            self.colors = Colors::default();
            let now = frame.time;
            if self.holes.reveal(self.out, &mut frame.placeholder, now) {
                self.out.retained.forget(Slot::Window(window.id()).id());
            }
            self.out.quads.extend_from_slice(self.content);
            self.read_texts(window);
            fade(&mut self.out.quads[start..], look.transparency);
            window.claim(frame, start..self.out.quads.len());
            self.text.words.spots.point(frame, window.id());
            if let Some(hint) = frame.tips.shown(window.id(), frame.time).cloned() {
                self.tool_tip(&hint, window.context, frame);
            }
        }
    }

    fn read_texts(&mut self, window: &ui::window::Window) {
        if !self.text.words.is_wanted() {
            return;
        }
        let mut texts = Vec::new();
        marked_texts(&window.root, window.origin, None, &mut texts);
        for (number, MarkedText { node, rect, seen }) in (0..).zip(texts) {
            let Some((place, author)) = reading_of(node) else { continue };
            let Some(read) = self.text.words.find(place, &author, &node.caption) else { continue };
            let reader = Reader { surface: Surface::Window(window.id()), text: number, read, seen: Some(seen), offset: (0, 0) };
            read_words(self.ui, self.text, self.out, node, rect, &reader);
        }
    }

    pub fn tool_tip(&mut self, hint: &ui::tooltip::Hint, context: ui::window::Context, frame: &mut ui::window::Frame) {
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
        (slot, origin, self.colors, self.ui as *const UiContent as usize, self.text.white, self.text.epoch(), self.assets.epoch()).hash(&mut h);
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
        let complete = match self.colors.paint(root) {
            Some(root) => self.draw(&root, origin),
            None => self.draw(root, origin),
        };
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
                let brings_clips = matches!(c, Command::Bitmap { .. });
                match c {
                    Command::Clip(rect) => clip = rect,
                    Command::Bitmap { name, dest, around, effect } => {
                        if let Some(&(_, quads)) = self.bitmaps.iter().find(|(n, _)| *n == name) {
                            if quads.iter().any(|q| q.tex.page == crate::engine::compose::PENDING_PAGE) {
                                self.holes.dig(self.out, self.text.white, dest, crate::windows::placeholders::key(name));
                            }
                            for q in quads {
                                let color = u32::from_be_bytes([0, q.color[0], q.color[1], q.color[2]]);
                                let filter = q.filter.and_then(|id| id.of(self.filters)).map(|filter| self.out.filter(filter));
                                push_with_alpha(
                                    self.out,
                                    q.translated(dest.x as f32, dest.y as f32).filter(filter),
                                    color,
                                    q.color[3],
                                    &Effect { etching: None, ..effect },
                                );
                            }
                            for q in self.out.quads[start..].iter_mut().filter(|q| q.clip != Clip::None) {
                                q.clip = around.map_or(q.clip, |around| q.clip.within(area(around)));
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
                    let is_narrowed = |q: &&mut Quad| !brings_clips || q.clip == Clip::None;
                    for q in self.out.quads[start..].iter_mut().filter(is_narrowed) {
                        q.clip = q.clip.within(area(r));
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

#[cfg(test)]
mod tests {
    use super::*;
    use render::atlas::TexRect;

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
