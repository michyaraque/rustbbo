use crate::arrange::{self, viewport, within};
pub use crate::desktop::{Context, Frame, Look, Pointer, Roll, WindowId};
use crate::expand::BUTTON_TEXT;
use crate::layout::Node;
use crate::paint::{TextSpec, text_spec};
use crate::param::{ALIGN_CENTER, ALIGN_RIGHT, DRAG_TARGET, H_CENTER, INPUT_PROCESSOR, PARENT_CONTEXT, V_CENTER};
use crate::scrollbar::{self, Range};
use crate::skin::{Rect, State};
use crate::target;
use crate::text::TextStyles;
use crate::tooltip::Hint;
use crate::wording::Wording;
use lift::{Hit, LiftDrag};
use scale::ScaleDrag;

mod lift;
mod press;
mod routes;
mod scale;
mod tree;
mod typing;

pub use tree::{Print, Tree};
pub use typing::Caret;

const CLOSE_BUTTON: &str = "header_button_close";
const CLOSE_TAG: &str = "close";
const INTERACTIVE: [&str; 6] = ["button", "container_button", "closebutton", "tab_container_button", "checkbox", "radiobutton"];

fn interactive(node: &Node) -> bool {
    INTERACTIVE.contains(&&*node.kind) || node.params & INPUT_PROCESSOR != 0
}

const BUTTONS: [&str; 6] = ["button", "button_thick", "button_group_left", "button_group_center", "button_group_right", "tooltip"];

fn fit_button(node: &mut Node) {
    if !BUTTONS.contains(&&*node.kind) {
        return;
    }
    let Some(label) = node.children.iter_mut().find(|c| &*c.name == BUTTON_TEXT && !c.caption.is_empty()) else { return };
    let (min, max) = node.width_limits;
    let width = label.rect.w.max(min);
    let width = if max > 0 { width.min(max) } else { width };
    label.rect.x =
        if label.params & H_CENTER == H_CENTER { centred(width, label.rect.w, label.params) } else { (width - label.rect.w) / 2 };
    if label.params & V_CENTER == V_CENTER {
        label.rect.y = centred(node.rect.h, label.rect.h, label.params);
    }
    let grown = width - node.rect.w;
    match node.params & ALIGN_CENTER {
        ALIGN_CENTER => node.rect.x -= grown / 2,
        ALIGN_RIGHT => node.rect.x -= grown,
        _ => {}
    }
    node.rect.w = width;
}

fn centred(parent: i32, size: i32, params: u32) -> i32 {
    if parent < size && params & PARENT_CONTEXT != 0 { 0 } else { parent.div_euclid(2) - size.div_euclid(2) }
}

const TEXT_GUTTER: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sizing {
    Label,
    Width,
    Height,
}

impl Sizing {
    fn of(node: &Node) -> Option<Self> {
        match (&*node.kind, node.var("auto_size")) {
            ("label", _) => Some(Self::Label),
            ("text" | "formatted_text" | "link", Some("left")) => Some(Self::Width),
            ("text" | "formatted_text" | "link", Some("center" | "right")) => Some(Self::Height),
            _ => None,
        }
    }
}

fn fit_text(node: &mut Node, sizing: Sizing, styles: &TextStyles, measure: &mut impl FnMut(&str, &TextSpec, Option<i32>) -> (i32, i32)) {
    let old = (node.rect.w, node.rect.h);
    let [left, top, right, bottom] = node.margins;
    let (across, down) = (left + right + TEXT_GUTTER, top + bottom + TEXT_GUTTER);
    let wraps = node.var("word_wrap") == Some("true");
    let (width, height) = match (node.caption.is_empty(), wraps) {
        (true, _) if sizing == Sizing::Label => return,
        (true, false) if sizing == Sizing::Width => (within(across, node.width_limits), down),
        (true, _) => (old.0, down),
        (false, true) => (old.0, measure(&node.caption, &text_spec(node, styles), Some(old.0 - across)).1 + down),
        (false, false) => {
            let (w, h) = measure(&node.caption, &text_spec(node, styles), None);
            (if sizing == Sizing::Height { old.0 } else { within(w + across, node.width_limits) }, h + down)
        }
    };
    let keeps_height = sizing == Sizing::Label && width == old.0;
    node.rect.w = width;
    node.rect.h = if keeps_height { old.1.max(height) } else { within(height, node.height_limits) };
    node.realign(old);
}

fn scroll_at(node: &mut Node, origin: (i32, i32), point: (i32, i32), delta: i32) -> bool {
    if !node.visible {
        return false;
    }
    let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let inside = point.0 >= r.x && point.1 >= r.y && point.0 < r.x + r.w && point.1 < r.y + r.h;
    if !inside {
        return false;
    }
    if node.children.iter_mut().any(|c| scroll_at(c, (r.x, r.y), point, delta)) {
        return true;
    }
    if viewport(node) && node.extent > node.rect.h {
        node.scroll = (node.scroll + delta).clamp(0, node.extent - node.rect.h);
        return true;
    }
    false
}

fn find<'a>(node: &'a Node, origin: (i32, i32), point: (i32, i32), path: &mut Vec<&'a str>) -> bool {
    if !node.visible {
        return false;
    }
    let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let inside = point.0 >= r.x && point.1 >= r.y && point.0 < r.x + r.w && point.1 < r.y + r.h;
    path.push(&node.name);
    if inside || !node.clipping {
        for child in node.children.iter().rev() {
            if find(child, (r.x, r.y), point, path) {
                return true;
            }
        }
    }
    if inside && interactive(node) {
        return true;
    }
    path.pop();
    false
}

fn found(node: &Node, origin: (i32, i32), point: (i32, i32)) -> Option<&Node> {
    if !node.visible {
        return None;
    }
    let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let inside = point.0 >= r.x && point.1 >= r.y && point.0 < r.x + r.w && point.1 < r.y + r.h;
    if inside || !node.clipping {
        for child in node.children.iter().rev() {
            if let Some(n) = found(child, (r.x, r.y), point) {
                return Some(n);
            }
        }
    }
    (inside && interactive(node)).then_some(node)
}

pub const KEEP_STATE: &str = "_KEEP_STATE";

fn set_states(node: &mut Node, target: Option<&[String]>, depth: usize, state: State) {
    let on_path = target.is_some_and(|t| t.get(depth).is_some_and(|n| *n == *node.name));
    if matches!(node.state, State::Disabled | State::Selected) || node.has_tag(KEEP_STATE) {
        return;
    }
    node.state = if on_path && target.is_some_and(|t| t.len() == depth + 1) { state } else { State::Default };
    for c in &mut node.children {
        set_states(c, if on_path { target } else { None }, depth + 1, state);
    }
}

#[derive(Debug, Clone)]
pub struct Window {
    pub root: Tree,
    pub origin: (i32, i32),
    pub anchored: bool,
    pub visible: bool,
    pub lets_clicks_through: bool,
    pub context: Context,
    id: WindowId,
    lift: Option<LiftDrag>,
    scale: Option<ScaleDrag>,
    resized: (i32, i32),
    pressed: Option<(Vec<usize>, State)>,
    scratch: Vec<usize>,
    settled: Option<(Print, u64)>,
    worded: Option<(Print, u32)>,
}

fn claim_parts(node: &Node, at: (i32, i32), frame: &mut Frame) {
    for child in node.children.iter().filter(|child| child.visible) {
        let rect = Rect::new(at.0 + child.rect.x, at.1 + child.rect.y, child.rect.w, child.rect.h);
        if target::processes_input(child) {
            frame.claim_rect(rect, Pointer::Hand);
        } else {
            claim_parts(child, (rect.x, rect.y), frame);
        }
    }
}

impl Window {
    pub fn new(root: Node) -> Self {
        Self {
            root: Tree::new(root),
            origin: (0, 0),
            anchored: false,
            visible: true,
            lets_clicks_through: false,
            context: Context::default(),
            id: WindowId::next(),
            lift: None,
            scale: None,
            resized: (0, 0),
            pressed: None,
            scratch: Vec::new(),
            settled: None,
            worded: None,
        }
    }

    pub fn reword(&mut self, wording: &Wording) -> bool {
        if wording.epoch() == 0 || self.worded == Some((self.root.print(), wording.epoch())) {
            return false;
        }
        let is_changed = wording.write(&mut self.root);
        self.worded = Some((self.root.print(), wording.epoch()));
        is_changed
    }

    pub fn in_context(mut self, context: Context) -> Self {
        self.context = context;
        self
    }

    pub fn id(&self) -> WindowId {
        self.id
    }

    pub fn replace_root(&mut self, root: Node) {
        self.root = Tree::new(root);
        self.lift = None;
        self.pressed = None;
    }

    pub fn node_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.root.find_mut(name)
    }

    pub fn amend<R>(&mut self, path: &[&str], change: impl FnOnce(&mut Node) -> R) -> Option<R> {
        self.root.amend(path, change)
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        if (self.root.rect.w, self.root.rect.h) != (width, height) {
            self.root.resize(width, height);
        }
    }

    fn differs(&self, name: &str, test: impl FnOnce(&Node) -> bool) -> bool {
        self.root.find(name).is_some_and(test)
    }

    fn set_state(&mut self, name: &str, state: State) {
        if self.differs(name, |n| n.state != state)
            && let Some(n) = self.root.find_mut(name)
        {
            n.state = state;
        }
    }

    pub fn show(&mut self, name: &str, visible: bool) {
        self.show_at(&[name], visible);
    }

    pub fn caption(&mut self, name: &str, text: impl Into<String>) {
        let text = text.into();
        if self.differs(name, |n| n.caption != text)
            && let Some(n) = self.root.find_mut(name)
        {
            n.caption = text;
        }
    }

    pub fn enable(&mut self, name: &str, enabled: bool) {
        self.set_state(name, if enabled { State::Default } else { State::Disabled });
    }

    pub fn select(&mut self, name: &str, selected: bool) {
        self.set_state(name, if selected { State::Selected } else { State::Default });
    }

    pub fn rect_of(&self, name: &str) -> Option<Rect> {
        self.placed(&[name])
    }

    fn placed(&self, path: &[&str]) -> Option<Rect> {
        let area = self.root.rect_at(path)?;
        Some(Rect::new(self.origin.0 + area.x, self.origin.1 + area.y, area.w, area.h))
    }

    pub fn node_at(&self, path: &[&str]) -> Option<&Node> {
        self.root.node_at(path)
    }

    pub fn node_at_mut(&mut self, path: &[&str]) -> Option<&mut Node> {
        self.root.node_at_mut(path)
    }

    pub fn rect_at(&self, path: &[&str]) -> Option<Rect> {
        fn walk(node: &Node, origin: (i32, i32), path: &[&str]) -> Option<Rect> {
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            let path = if path.first().is_some_and(|n| *n == &*node.name) { &path[1..] } else { path };
            if path.is_empty() {
                return Some(r);
            }
            node.children.iter().find_map(|c| walk(c, (r.x, r.y), path))
        }
        if path.is_empty() {
            return None;
        }
        self.placed(path).or_else(|| walk(&self.root, self.origin, path))
    }

    pub fn autosize(&mut self, styles: &TextStyles, fonts: u64, measure: &mut impl FnMut(&str, &TextSpec, Option<i32>) -> (i32, i32)) {
        fn walk(node: &mut Node, styles: &TextStyles, measure: &mut impl FnMut(&str, &TextSpec, Option<i32>) -> (i32, i32)) {
            let old = (node.rect.w, node.rect.h);
            for i in 0..node.children.len() {
                let before = (node.children[i].rect.w, node.children[i].rect.h);
                walk(&mut node.children[i], styles, measure);
                arrange::recenter(node, i, before);
                arrange::reflect(node, i, before);
            }
            node.realign(old);
            fit_button(node);
            if let Some(sizing) = Sizing::of(node) {
                fit_text(node, sizing, styles, measure);
            }
        }
        let before = self.root.print();
        if self.settled == Some((before, fonts)) {
            return;
        }
        walk(&mut self.root, styles, measure);
        self.arrange();
        self.settled = (self.root.print() == before).then_some((before, fonts));
    }

    pub fn scroll_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
        if !self.reached(x, y) {
            return false;
        }
        if self.visible
            && let Some(Hit { target, .. }) = self.scrollbar_under(x, y)
        {
            let range = Range::of(scrollbar::at_path(&self.root, &target));
            let scroll = range.by(delta);
            self.set_scroll(&target, scroll);
            return scroll != range.scroll;
        }
        let scrolled = self.visible && scroll_at(&mut self.root, self.origin, (x, y), delta);
        if scrolled {
            self.arrange();
        }
        scrolled
    }

    pub fn drag_handle(&self, x: i32, y: i32) -> bool {
        if !self.visible || !self.reached(x, y) {
            return false;
        }
        let Some(drag) = target::under(&self.root, self.origin, (x, y)).and_then(|t| target::drag_target(&self.root, &t)) else {
            return false;
        };
        !scrollbar::is_lift(scrollbar::at_path(&self.root, &drag))
    }

    pub fn arrange(&mut self) {
        arrange::bind_scrollbars(&mut self.root);
        arrange::arrange(&mut self.root);
    }

    pub fn pointer(&mut self, frame: &mut Frame) {
        if !self.visible {
            self.lift = None;
            self.scale = None;
            self.pressed = None;
            return;
        }
        if self.scale.is_some() {
            if frame.down {
                self.drag_scale(frame.mouse);
            } else {
                self.scale = None;
            }
        }
        if let Some(drag) = self.lift.clone() {
            if frame.down {
                self.drag_lift(&drag, frame.mouse.1);
            } else {
                self.lift = None;
            }
        }
        if let Some((x, y)) = frame.pressed
            && frame.receives(self.id, x, y)
        {
            let target = target::under(&self.root, self.origin, (x, y));
            if let Some(t) = &target {
                frame.activate_pressed(self.id);
                self.scale = ScaleDrag::begin(&self.root, t, (x, y));
                if let Some(element) = press::rect_at(&self.root, self.origin, t) {
                    frame.hold(self.id, element);
                }
            }
            self.press_down(target);
            self.press_scrollbar(x, y);
        }
        self.track_press(frame.mouse, frame.down);
        self.report_tip(frame);
    }

    fn report_tip(&mut self, frame: &mut Frame) {
        let (x, y) = frame.mouse;
        if !self.contains(x, y) || !frame.receives(self.id, x, y) {
            return;
        }
        if !target::under_into(&self.root, self.origin, (x, y), &mut self.scratch) {
            return;
        }
        let node = scrollbar::at_path(&self.root, &self.scratch);
        if frame.tips.keep(self.id, &self.scratch, node) {
            return;
        }
        if let Some(hint) = Hint::of(self.id, self.scratch.clone(), node) {
            frame.tips.see(hint);
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y, self.root.rect.w, self.root.rect.h)
    }

    pub fn center(&mut self, desktop: (i32, i32)) {
        let r = self.root.rect;
        self.origin = ((desktop.0 - r.w) / 2 - r.x, (desktop.1 - r.h) / 2 - r.y);
    }

    pub fn keep_inside(&mut self, desktop: (i32, i32)) {
        if self.anchored || desktop.0 <= 0 || desktop.1 <= 0 || self.root.params & DRAG_TARGET != DRAG_TARGET {
            return;
        }
        let b = self.bounds();
        let x = b.x.min(desktop.0 - b.w).max(0);
        let y = b.y.min(desktop.1 - b.h).max(0);
        if (x, y) != (b.x, b.y) {
            self.root.rect.x += x - b.x;
            self.root.rect.y += y - b.y;
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.visible && self.bounds().contains(x, y) && self.reached(x, y)
    }

    fn reached(&self, x: i32, y: i32) -> bool {
        crate::desktop::reaches(self.id, x, y)
    }

    pub fn claim(&self, frame: &mut Frame, quads: std::ops::Range<usize>) {
        if self.visible {
            let pointer = self.pointer_at(frame.mouse.0, frame.mouse.1);
            frame.claim_window(self.id, self.context, self.bounds(), pointer, quads);
            if let Some(button) = self.close_button() {
                frame.closable(self.id, button);
            }
            if self.lets_clicks_through {
                frame.open_to_the_room(self.id);
                claim_parts(&self.root, (self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y), frame);
            }
        }
    }

    pub fn close_button(&self) -> Option<Rect> {
        fn walk(node: &Node, origin: (i32, i32)) -> Option<Rect> {
            if !node.visible {
                return None;
            }
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            if &*node.name == CLOSE_BUTTON || node.has_tag(CLOSE_TAG) {
                return Some(r);
            }
            node.children.iter().find_map(|c| walk(c, (r.x, r.y)))
        }
        walk(&self.root, self.origin)
    }

    pub fn accepts(&self, frame: &Frame, x: i32, y: i32) -> bool {
        self.contains(x, y) && frame.topmost(self.id, x, y)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Vec<String>> {
        if !self.visible || !self.reached(x, y) {
            return None;
        }
        let mut path = Vec::new();
        find(&self.root, self.origin, (x, y), &mut path).then(|| path.into_iter().map(str::to_string).collect())
    }

    pub fn is_disabled_at(&self, x: i32, y: i32) -> bool {
        found(&self.root, self.origin, (x, y)).is_some_and(|node| node.state == State::Disabled)
    }

    pub fn pointer_at(&self, x: i32, y: i32) -> Option<Pointer> {
        if !self.contains(x, y) {
            return None;
        }
        let Some(hit) = found(&self.root, self.origin, (x, y)) else { return Some(Pointer::Arrow) };
        Some(match &*hit.kind {
            _ if hit.state == State::Disabled || hit.var("interactive_cursor_disabled") == Some("true") => Pointer::Arrow,
            "input" | "password" => Pointer::Text,
            _ if target::shows_hand(hit) || self.scales_at((x, y)) => Pointer::Hand,
            _ => Pointer::Arrow,
        })
    }

    pub fn hover(&mut self, x: i32, y: i32, pressed: bool) {
        let target = self.hit(x, y);
        let state = if pressed { State::Pressed } else { State::Hovering };
        set_states(&mut self.root, target.as_deref(), 0, state);
    }
}

#[cfg(test)]
mod tests;
