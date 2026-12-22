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

pub fn rows(layers: &[Layer]) -> Option<(i32, i32)> {
    layers.iter().map(|l| (l.y, l.y + i32::from(l.frame.h))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

pub const MAX_CHARS: usize = 1000;

pub struct LabelView {
    data: FurnitureLabel,
    can_modify: bool,
    open: bool,
    hovered: bool,
    input: String,
    last_submitted: Option<String>,
    focused: bool,
    overflows: bool,
    window: Option<Window>,
    position: Option<(i32, i32)>,
    scale: i32,
}

impl LabelView {
    pub fn new(data: FurnitureLabel, can_modify: bool) -> Self {
        let input = data.text.clone();
        Self {
            data,
            can_modify,
            open: false,
            hovered: false,
            input,
            last_submitted: None,
            focused: false,
            overflows: false,
            window: None,
            position: None,
            scale: 1,
        }
    }

    pub fn editable(&self) -> bool {
        self.interactive() && self.can_modify
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn set_focused(&mut self, focused: bool) {
        if self.focused != focused {
            self.focused = focused;
            self.window = None;
        }
    }

    pub fn type_text(&mut self, text: &str) {
        let text: String = text.chars().take(MAX_CHARS).collect();
        if self.input != text {
            self.input = text;
            self.window = None;
        }
    }

    pub fn save_if_changed(&mut self) -> Option<String> {
        if !self.can_modify {
            if self.input != self.data.text {
                self.input.clone_from(&self.data.text);
                self.window = None;
            }
            return None;
        }
        if self.input == self.data.text || self.last_submitted.as_deref() == Some(self.input.as_str()) {
            return None;
        }
        self.last_submitted = Some(self.input.clone());
        Some(self.input.clone())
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

    pub fn interactive(&self) -> bool {
        self.open || (self.data.always_open && (self.can_modify || self.overflows))
    }

    pub fn set_open(&mut self, open: bool) -> Option<String> {
        if self.open == open {
            return None;
        }
        let saved = if open { None } else { self.save_if_changed() };
        self.open = open;
        self.window = None;
        saved
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        if self.hovered != hovered {
            self.hovered = hovered;
            self.window = None;
        }
    }

    pub fn apply(&mut self, data: FurnitureLabel, can_modify: bool) {
        if self.data == data && self.can_modify == can_modify {
            return;
        }
        let keep = self.focused && self.input != self.data.text && self.last_submitted.as_deref() != Some(self.input.as_str());
        self.data = data;
        self.can_modify = can_modify;
        self.last_submitted = None;
        if !keep || !self.can_modify {
            self.input.clone_from(&self.data.text);
        }
        self.window = None;
    }

    pub fn input_hit(&self, x: i32, y: i32) -> bool {
        let (Some(window), Some((ox, oy))) = (self.window.as_ref(), self.position) else { return false };
        let s = self.scale.max(1);
        let local = (window.origin.0 + (x - ox) / s, window.origin.1 + (y - oy) / s);
        window.rect_of(INPUT).is_some_and(|r| r.contains(local.0, local.1))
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
        let placeholder = self.shown() && self.can_modify && self.input.is_empty();
        if let Some(n) = root.find_mut(PLACEHOLDER) {
            n.visible = placeholder;
        }
        let mut window = Window::new(root);
        window.arrange();
        let overflow = self.size_input(&mut window, ui, text);
        window.show(SCROLLBAR, overflow);
        self.overflows = overflow;
        self.window = Some(window);
    }

    fn size_input(&self, window: &mut Window, ui: &UiContent, text: &mut TextCache) -> bool {
        let Some(input) = window.node_mut(INPUT) else { return false };
        input.caption.clone_from(&self.input);
        input.vars.insert("word_wrap".into(), "false".into());
        input.vars.insert("caret".into(), if self.focused { "true" } else { "false" }.into());
        let (min_w, max_w) = input.width_limits;
        let (min_h, max_h) = input.height_limits;
        let [left, top, right, bottom] = ui::spec::text_margins(input);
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
        WindowPainter::new(ui, assets, text, out).paint_tree(&window.root, window.origin);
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

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LABEL_DEFAULT_COLOR, LABEL_VISIBILITY_EVERYONE};

    fn label(text: &str) -> FurnitureLabel {
        FurnitureLabel {
            furniture_id: 3,
            text: text.into(),
            bubble_color: LABEL_DEFAULT_COLOR,
            visibility: LABEL_VISIBILITY_EVERYONE,
            always_open: false,
        }
    }

    #[test]
    fn edits_are_sent_once_and_only_when_changed() {
        let mut v = LabelView::new(label("a"), true);
        v.set_open(true);
        assert_eq!(v.save_if_changed(), None);
        v.type_text("ab");
        assert_eq!(v.save_if_changed(), Some("ab".into()));
        assert_eq!(v.save_if_changed(), None);
    }

    #[test]
    fn closing_saves_and_readers_get_the_confirmed_text_back() {
        let mut v = LabelView::new(label("a"), true);
        v.set_open(true);
        v.type_text("b");
        assert_eq!(v.set_open(false), Some("b".into()));
        let mut reader = LabelView::new(label("a"), false);
        reader.type_text("x");
        assert_eq!(reader.save_if_changed(), None);
        assert_eq!(reader.input(), "a");
    }

    #[test]
    fn readers_only_reach_labels_that_are_open_or_too_long() {
        let mut v = LabelView::new(FurnitureLabel { always_open: true, ..label("a") }, false);
        assert!(!v.interactive());
        v.overflows = true;
        assert!(v.interactive() && !v.editable());
        let mut closed = LabelView::new(label("a"), false);
        closed.set_open(true);
        assert!(closed.interactive() && !closed.editable());
    }

    #[test]
    fn updates_keep_unsent_typing_while_focused() {
        let mut v = LabelView::new(label("a"), true);
        v.set_focused(true);
        v.type_text("typing");
        v.apply(label("server"), true);
        assert_eq!(v.input(), "typing");
        v.set_focused(false);
        v.apply(label("again"), true);
        assert_eq!(v.input(), "again");
    }

    #[test]
    fn integer_label_scale_follows_room_size_and_zoom() {
        assert_eq!(label_scale(64.0, 1), 1);
        assert_eq!(label_scale(64.0, 2), 2);
        assert_eq!(label_scale(32.0, 1), 1);
    }
}
