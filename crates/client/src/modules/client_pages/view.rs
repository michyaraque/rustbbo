use render::{Clip, DrawList};
use ui::html::StyleSheet;
use ui::layout::Node;
use ui::rich::{Field, RichLayout};
use ui::scrollbar::{self, Part, Range};
use ui::skin::Rect;
use ui::window::{Frame, Pointer, Window};

use super::page::Page;
use super::pictures::Pictures;
use super::scroll::{BarWheel, STEP, TextScroll};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::windows::rich_html::{Fonts, base_style};
use crate::windows::WindowPainter;

pub const CONTENT: &str = "content";
const SCROLLER: &str = "scroller";
const TRACK: &str = "slider_track";
const LIFT: &str = "slider_bar";
const CLOSES: [&str; 2] = ["header_button_close", "close"];
const GUTTER_LEFT: f64 = 2.0;
const GUTTER_TOP: f64 = 2.0;
const GUTTERS: f64 = 4.0;
const TAB: &str = "\t";

pub struct PageView {
    pub window: Window,
    sheet: StyleSheet,
    parsed: ui::html::Parsed,
    layout: Option<RichLayout>,
    laid_width: i32,
    pictures: Pictures,
    scroll: TextScroll,
    bar_wheel: BarWheel,
    lift_grab: Option<i32>,
    pub drag: Option<(i32, i32)>,
    text: DrawList,
}

impl PageView {
    pub fn new(layout: &Node, sheet: StyleSheet) -> Self {
        let mut window = Window::new(layout.clone());
        window.caption(CONTENT, "");
        window.arrange();
        Self {
            window,
            sheet,
            parsed: ui::html::Parsed::default(),
            layout: None,
            laid_width: 0,
            pictures: Pictures::default(),
            scroll: TextScroll::default(),
            bar_wheel: BarWheel::default(),
            lift_grab: None,
            drag: None,
            text: DrawList::default(),
        }
    }

    pub fn show(&mut self, page: &Page) {
        self.window.root.set_caption(&page.caption);
        self.parsed = ui::html::parse(&page.html, Some(&self.sheet));
        self.pictures = Pictures::new(&self.parsed.images);
        self.layout = None;
        self.scroll.reset();
        self.bar_wheel = BarWheel::default();
        self.window.visible = true;
    }

    fn content(&self) -> Option<(Rect, &Node)> {
        Some((self.window.rect_of(CONTENT)?, self.window.root.find(CONTENT)?))
    }

    fn ensure_layout(&mut self, ui: &UiContent, cache: &mut TextCache) {
        let Some((rect, node)) = self.content() else { return };
        if self.layout.is_some() && self.laid_width == rect.w {
            return;
        }
        let (base, antialias, kerning) = base_style(ui, node);
        let runs = ui::html::resolve(&self.parsed, &base, Some(&self.sheet));
        let mut fonts = Fonts { cache, antialias, kerning };
        let field = Field {
            width: (rect.w as f64 - GUTTERS).max(1.0),
            wraps: node.var("word_wrap") == Some("true"),
            multiline: node.var("multiline") == Some("true"),
        };
        self.layout = Some(ui::rich::layout_with_pictures(&runs, &self.pictures.placeable(), &base, field, &mut fonts));
        self.laid_width = rect.w;
    }

    fn viewport(&self) -> f64 {
        self.content().map_or(1.0, |(r, _)| (r.h as f64 - GUTTERS).max(1.0))
    }

    fn max_scroll(&self) -> f64 {
        let height = self.content().map_or(0.0, |(r, _)| r.h as f64);
        self.layout.as_ref().map_or(0.0, |l| (l.text_height - height).max(0.0))
    }

    fn max_lines(&self) -> usize {
        self.layout.as_ref().map_or(1, |l| l.max_scroll_v(self.viewport()))
    }

    fn sync_scrollbar(&mut self) {
        let height = self.content().map_or(0, |(r, _)| r.h);
        let max = self.max_scroll();
        let fraction = self.scroll.fraction;
        let Some(bar) = self.window.node_mut(SCROLLER) else { return };
        let extent = (max + height as f64).round() as i32;
        scrollbar::sync(bar, Range { visible: height, extent, scroll: (fraction * max).round() as i32 });
        let Some(track) = bar.find_mut(TRACK) else { return };
        let track_h = track.rect.h;
        if let Some(lift) = track.find_mut(LIFT) {
            lift.rect.y = (fraction * (track_h - lift.rect.h) as f64).round() as i32;
        }
    }

    pub fn closes(&self, x: i32, y: i32) -> bool {
        self.window.hit(x, y).is_some_and(|path| path.iter().any(|n| CLOSES.contains(&n.as_str())))
    }

    pub fn link_at(&self, x: i32, y: i32) -> Option<String> {
        let (rect, _) = self.content()?;
        if !rect.contains(x, y) {
            return None;
        }
        let layout = self.layout.as_ref()?;
        let window = layout.scroll_window(self.scroll.line, self.viewport());
        let local_y = y as f64 - rect.y as f64 - GUTTER_TOP + window.offset_y;
        let local_x = x as f64 - rect.x as f64 - GUTTER_LEFT;
        let line = layout.lines[window.first..window.end].iter().find(|l| local_y >= l.y && local_y < l.y + l.height)?;
        let fragment = line.fragments.iter().find(|f| local_x >= f.x && local_x < f.x + f.width)?;
        fragment.style.href.clone()
    }

    fn scrollbar_origin(&self) -> Option<(i32, i32)> {
        let bar = self.window.rect_of(SCROLLER)?;
        let node = self.window.root.find(SCROLLER)?;
        Some((bar.x - node.rect.x, bar.y - node.rect.y))
    }

    pub fn press(&mut self, x: i32, y: i32) -> bool {
        let (Some(origin), Some(bar)) = (self.scrollbar_origin(), self.window.root.find(SCROLLER)) else { return false };
        if bar.state == ui::skin::State::Disabled {
            return false;
        }
        let Some(part) = scrollbar::part(bar, origin, (x, y)) else { return false };
        let (max, max_lines, before) = (self.max_scroll(), self.max_lines(), self.scroll.fraction);
        let visible = self.content().map_or(0.0, |(r, _)| r.h as f64);
        match part {
            Part::Decrement => self.scroll.step(-STEP, max, max_lines),
            Part::Increment => self.scroll.step(STEP, max, max_lines),
            Part::Track { y } => {
                let lift = bar.find(TRACK).and_then(|t| t.find(LIFT)).map(|l| l.rect);
                match lift {
                    Some(l) if y < l.y => self.scroll.step(-(visible - STEP), max, max_lines),
                    Some(l) if y > l.y + l.h => self.scroll.step(visible - STEP, max, max_lines),
                    _ => {}
                }
            }
            Part::Lift { grab } => self.lift_grab = Some(grab),
        }
        self.bar_wheel.follow(self.scroll.fraction - before);
        true
    }

    pub fn drag_lift(&mut self, y: i32) {
        let Some(grab) = self.lift_grab else { return };
        let Some(track) = self.window.rect_at(&[SCROLLER, TRACK]) else { return };
        let Some(lift) = self.window.root.find(SCROLLER).and_then(|b| b.find(TRACK)).and_then(|t| t.find(LIFT)).map(|l| l.rect) else {
            return;
        };
        let room = track.h - lift.h;
        if room <= 0 {
            return;
        }
        let top = (y - track.y - grab).clamp(0, room);
        let fraction = if top != 0 { top as f64 / room as f64 } else { 0.0 };
        let (max_lines, before) = (self.max_lines(), self.scroll.fraction);
        self.scroll.set_fraction(fraction, max_lines);
        self.bar_wheel.follow(self.scroll.fraction - before);
    }

    pub fn release(&mut self) {
        self.lift_grab = None;
        self.drag = None;
    }

    pub fn wheel(&mut self, x: i32, y: i32, delta: f64, now_ms: f64) {
        let max_lines = self.max_lines();
        if self.window.rect_of(CONTENT).is_some_and(|r| r.contains(x, y)) {
            let before = self.scroll.fraction;
            self.scroll.wheel(delta, max_lines);
            self.bar_wheel.follow(self.scroll.fraction - before);
        } else if self.max_scroll() > 0.0 && self.window.rect_of(SCROLLER).is_some_and(|r| r.contains(x, y)) {
            self.bar_wheel.scroll(&mut self.scroll, delta, now_ms, max_lines);
        }
    }

    pub fn tick(&mut self, now_ms: f64) {
        if self.bar_wheel.is_running() {
            let max_lines = self.max_lines();
            self.bar_wheel.tick(&mut self.scroll, now_ms, max_lines);
        }
    }

    fn is_over_links(&self, (x, y): (i32, i32)) -> bool {
        !self.parsed.links.is_empty() && self.content().is_some_and(|(r, _)| r.contains(x, y)) && self.window.contains(x, y)
    }

    pub fn draw(&mut self, ui: &UiContent, assets: &mut AssetStore, cache: &mut TextCache, out: &mut DrawList, frame: &mut Frame) {
        if self.window.visible {
            self.window.keep_inside(frame.desktop);
            if self.pictures.load(assets) {
                self.layout = None;
            }
            self.ensure_layout(ui, cache);
            self.sync_scrollbar();
        }
        let mut text = std::mem::take(&mut self.text);
        text.quads.clear();
        if self.window.visible {
            self.draw_text(ui, assets, cache, &mut text);
        }
        WindowPainter::new(ui, assets, cache, out).with_content(&text.quads).window(&mut self.window, frame);
        self.text = text;
        if self.window.visible && self.is_over_links(frame.mouse) {
            frame.point(self.window.id(), Pointer::Hand);
        }
    }

    fn draw_text(&self, ui: &UiContent, assets: &AssetStore, cache: &mut TextCache, out: &mut DrawList) {
        let (Some((rect, node)), Some(layout)) = (self.content(), self.layout.as_ref()) else { return };
        let (_, antialias, kerning) = base_style(ui, node);
        let fonts = Fonts { cache, antialias, kerning };
        let window = layout.scroll_window(self.scroll.line, self.viewport());
        let clip = Clip::Rect { x: rect.x as f32, y: rect.y as f32, w: rect.w as f32, h: rect.h as f32 };
        for line in &layout.lines[window.first..window.end] {
            let baseline = rect.y as f64 + GUTTER_TOP + line.y + line.metrics.baseline - window.offset_y;
            for fragment in line.fragments.iter().filter(|f| f.text != TAB) {
                let style = fonts.style(&fragment.style);
                let x = (rect.x as f64 + GUTTER_LEFT + fragment.x).round() as f32;
                let top = baseline as f32 - fonts.cache.ascent(style);
                fonts.cache.draw(out, style, x, top, &fragment.text);
                if fragment.style.underline && !fragment.text.trim().is_empty() {
                    fonts.cache.underline(out, style, x, top, fragment.width as f32);
                }
            }
        }
        self.pictures.draw(assets, out, layout, (rect.x as f64 + GUTTER_LEFT, rect.y as f64 + GUTTER_TOP - window.offset_y));
        for quad in &mut out.quads {
            *quad = quad.clip(clip);
        }
    }
}
