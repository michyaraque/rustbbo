use proto::messages::FurnitureLabel;
use render::{Clip, DrawList};
use room::furni::Layer;
use ui::layout::Node;
use ui::window::{Frame as UiFrame, Pointer, Window};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::windows::WindowPainter;

const PREVIEW_BLEND: f32 = 0.7;
const LABEL_MARGIN_TOP: f64 = 4.0;
const TEXT_FIELD_PADDING: i32 = 4;
const BASE_GEOMETRY_SCALE: f64 = 64.0;
const INPUT: &str = "input";
const SCROLLBAR: &str = "scrollbar";
const PLACEHOLDER: &str = "placeholder";

pub fn label_scale(geometry_scale: f64, zoom: u32) -> i32 {
    ((geometry_scale / BASE_GEOMETRY_SCALE) * zoom.max(1) as f64).round().max(1.0) as i32
}

pub fn bounds(layers: &[Layer]) -> Option<(i32, i32)> {
    layers.iter().map(|l| (l.x, l.y)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))
}

pub struct LabelView {
    data: FurnitureLabel,
    can_modify: bool,
    open: bool,
    hovered: bool,
    window: Option<Window>,
    position: Option<(i32, i32)>,
    scale: i32,
}

impl LabelView {
    pub fn new(data: FurnitureLabel, can_modify: bool) -> Self {
        Self { data, can_modify, open: false, hovered: false, window: None, position: None, scale: 1 }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn needs_position(&self) -> bool {
        self.open || self.hovered || self.data.always_open
    }

    fn shown(&self) -> bool {
        self.open || self.data.always_open
    }

    fn interactive(&self) -> bool {
        self.open || (self.data.always_open && self.can_modify)
    }

    pub fn set_open(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.window = None;
        }
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        if self.hovered != hovered {
            self.hovered = hovered;
            self.window = None;
        }
    }

    pub fn apply(&mut self, data: FurnitureLabel, can_modify: bool) {
        if self.data != data || self.can_modify != can_modify {
            self.data = data;
            self.can_modify = can_modify;
            self.window = None;
        }
    }

    pub fn clear_position(&mut self) {
        self.position = None;
    }

    pub fn layout(&mut self, ui: &UiContent, text: &mut TextCache) {
        if self.window.is_some() {
            return;
        }
        let mut root = ui.furniture_label.root.clone();
        root.color = Some(self.data.bubble_color as u32 & 0xFF_FFFF);
        root.blend = if self.shown() { 1.0 } else { PREVIEW_BLEND };
        let placeholder = self.shown() && self.can_modify && self.data.text.is_empty();
        if let Some(n) = root.find_mut(PLACEHOLDER) {
            n.visible = placeholder;
        }
        let mut window = Window::new(root);
        window.arrange();
        let overflow = self.size_input(&mut window, ui, text);
        window.show(SCROLLBAR, overflow);
        self.window = Some(window);
    }

    fn size_input(&self, window: &mut Window, ui: &UiContent, text: &mut TextCache) -> bool {
        let Some(input) = window.node_mut(INPUT) else { return false };
        input.caption.clone_from(&self.data.text);
        input.vars.insert("word_wrap".into(), "false".into());
        let (min_w, max_w) = input.width_limits;
        let (min_h, max_h) = input.height_limits;
        let [left, top, right, bottom] = input.margins;
        let wanted_w = crate::windows::widest_line(ui, text, input).ceil() as i32 + left + right + TEXT_FIELD_PADDING;
        let width = wanted_w.min(max_w).max(min_w);
        if wanted_w > max_w {
            input.vars.insert("word_wrap".into(), "true".into());
        }
        let before = (input.rect.w, input.rect.h);
        input.rect.w = width;
        let wanted_h = crate::windows::text_height(ui, text, input) + top + bottom + TEXT_FIELD_PADDING;
        let height = wanted_h.min(max_h).max(min_h);
        input.rect.w = before.0;
        let (dw, dh) = (width - before.0, height - before.1);
        let root: &mut Node = &mut window.root;
        root.resize(root.rect.w + dw, root.rect.h + dh);
        wanted_h > max_h
    }

    pub fn place(&mut self, location: (f64, f64), top: Option<f64>, scale: i32) {
        let (Some(window), Some(top)) = (self.window.as_ref(), top) else {
            self.position = None;
            return;
        };
        self.scale = scale;
        let s = f64::from(scale);
        let (w, h) = (f64::from(window.root.rect.w) * s, f64::from(window.root.rect.h) * s);
        let x = (location.0 - w / 2.0 + 0.5).floor() as i32;
        let y = (top - h - LABEL_MARGIN_TOP * s + 0.5).floor() as i32;
        self.position = Some((x, y));
    }

    pub fn paint(&mut self, ui: &UiContent, assets: &mut AssetStore, text: &mut TextCache, frame: &mut UiFrame, out: &mut DrawList) {
        let visible = self.position.is_some() && (self.shown() || self.hovered);
        let interactive = self.interactive();
        let (Some(window), Some((x, y))) = (self.window.as_mut(), self.position) else { return };
        if !visible {
            return;
        }
        let r = window.root.rect;
        window.origin = (x - r.x, y - r.y);
        let start = out.quads.len();
        WindowPainter::new(ui, assets, text, out).paint(&window.root, window.origin);
        scale_quads(&mut out.quads[start..], (x as f32, y as f32), self.scale as f32);
        if interactive {
            let s = self.scale;
            frame.claim_rect(ui::skin::Rect::new(x, y, r.w * s, r.h * s), Pointer::Arrow);
        }
    }
}

fn scale_quads(quads: &mut [render::Quad], (ox, oy): (f32, f32), s: f32) {
    if s == 1.0 {
        return;
    }
    for q in quads {
        q.origin = [ox + (q.origin[0] - ox) * s, oy + (q.origin[1] - oy) * s];
        q.axis_x = [q.axis_x[0] * s, q.axis_x[1] * s];
        q.axis_y = [q.axis_y[0] * s, q.axis_y[1] * s];
        q.clip = match q.clip {
            Clip::Rect { x, y, w, h } => Clip::Rect { x: ox + (x - ox) * s, y: oy + (y - oy) * s, w: w * s, h: h * s },
            Clip::Circle { cx, cy, r } => Clip::Circle { cx: ox + (cx - ox) * s, cy: oy + (cy - oy) * s, r: r * s },
            Clip::None => Clip::None,
        };
    }
}
