use crate::arrange::{self, viewport, within};
pub use self::crossfade::Crossfade;
pub use crate::desktop::{Context, Frame, Look, Pointer, Roll, WindowId};
use crate::expand::{BUTTON_TEXT, HELP_BUTTON, HELP_PAGE, TEXT_GUTTER};
use crate::layout::Node;
use crate::paint::{TextSpec, text_spec};
use crate::param::{ALIGN_CENTER, ALIGN_RIGHT, DRAG_TARGET, H_CENTER, PARENT_CONTEXT, V_CENTER};
pub use crate::property::Caret;
use crate::scrollbar::{self, Range};
use crate::skin::{Rect, State};
use crate::target;
use crate::text::TextStyles;
use crate::tooltip::Hint;
use crate::wording::Wording;
use hover::Shown;
use lift::{Hit, LiftDrag};
use moving::Moving;
use rows::RowsDrag;
use scale::ScaleDrag;

mod crossfade;
mod hit;
mod hover;
mod lift;
mod moving;
mod press;
mod routes;
mod rows;
mod scale;
mod tree;
mod typing;

pub use rows::DRAGS_ROWS;
pub use tree::{Print, Tree};

pub const CLOSE_BUTTON: &str = "header_button_close";
const CLOSE_TAG: &str = "close";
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

pub const KEEP_STATE: &str = "_KEEP_STATE";

#[derive(Debug, Clone)]
pub struct Window {
    pub root: Tree,
    pub origin: (i32, i32),
    pub anchored: bool,
    pub visible: bool,
    pub lets_clicks_through: bool,
    pub context: Context,
    pub added_height: i32,
    pub empty_corner: Option<Rect>,
    pub magnified: i32,
    pub look: Crossfade,
    id: WindowId,
    lift: Option<LiftDrag>,
    rows: Option<RowsDrag>,
    scale: Option<ScaleDrag>,
    moving: Option<Moving>,
    moved: (i32, i32),
    resized: (i32, i32),
    is_scrolled: bool,
    pressed: Option<(Vec<usize>, State)>,
    shown: Option<Shown>,
    relit: bool,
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

fn around(empty: Rect, (width, height): (i32, i32)) -> impl Iterator<Item = Rect> {
    let below = empty.y + empty.h;
    let beside = if empty.x > 0 { Rect::new(0, empty.y, empty.x, empty.h) } else { Rect::new(empty.w, empty.y, width - empty.w, empty.h) };
    let bands = [Rect::new(0, 0, width, empty.y), beside, Rect::new(0, below, width, height - below)];
    let is_nothing = height <= 0;
    bands.into_iter().filter(move |band| band.h > 0 || is_nothing).take(if is_nothing { 1 } else { 3 })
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
            added_height: 0,
            empty_corner: None,
            magnified: 1,
            look: Crossfade::default(),
            id: WindowId::next(),
            lift: None,
            rows: None,
            scale: None,
            moving: None,
            moved: (0, 0),
            resized: (0, 0),
            is_scrolled: false,
            pressed: None,
            shown: None,
            relit: false,
            scratch: Vec::new(),
            settled: None,
            worded: None,
        }
    }

    pub fn crossfade(&mut self) {
        self.look.ask();
    }

    pub fn rebuilt(old: Option<Self>, root: Node) -> Self {
        match old {
            Some(mut window) => {
                window.replace_root(root);
                window
            }
            None => Self::new(root),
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
        self.moving = self.moving.take().filter(Moving::is_of_the_window);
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
            n.set_caption(&text);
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
        Some(self.enlarged(Rect::new(self.origin.0 + area.x, self.origin.1 + area.y, area.w, area.h)))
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
        self.placed(path).or_else(|| walk(&self.root, self.origin, path).map(|rect| self.enlarged(rect)))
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
        self.is_scrolled = true;
        let (x, y) = self.within((x, y));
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

    pub fn arrange(&mut self) {
        arrange::bind_scrollbars(&mut self.root);
        arrange::arrange(&mut self.root);
    }

    pub fn pointer(&mut self, frame: &mut Frame) {
        let turn = frame.take_turn(self.id).filter(|_| !self.is_scrolled);
        if let Some(((x, y), delta)) = turn {
            self.scroll_at(x, y, delta);
        }
        self.is_scrolled = false;
        if !self.visible {
            self.lift = None;
            self.rows = None;
            self.scale = None;
            self.moving = None;
            self.pressed = None;
            return;
        }
        if let Some(moving) = self.moving.take().filter(|_| frame.down) {
            self.follow(&moving, frame.mouse);
            self.moving = Some(moving);
        }
        let mouse = self.within(frame.mouse);
        if self.scale.is_some() {
            if frame.down {
                self.drag_scale(mouse);
            } else {
                self.scale = None;
            }
        }
        if let Some(drag) = self.lift.clone() {
            if frame.down {
                self.drag_lift(&drag, mouse.1);
            } else {
                self.lift = None;
            }
        }
        self.drag_rows(frame, mouse.1);
        self.track_hover(frame);
        if let Some((x, y)) = frame.pressed
            && frame.receives(self.id, x, y)
        {
            let pressed = (x, y);
            let (x, y) = self.within(pressed);
            let target = target::under(&self.root, self.origin, (x, y));
            if let Some(t) = &target {
                frame.activate_pressed(self.id);
                self.scale = ScaleDrag::begin(&self.root, t, (x, y));
                self.moving = self.begin_move(t, pressed);
                if let Some(element) = press::rect_at(&self.root, self.origin, t) {
                    frame.hold(self.id, self.enlarged(element));
                }
            }
            let rows = target.clone();
            self.press_down(target);
            self.press_scrollbar(x, y);
            self.rows = None;
            if let Some(rows) = rows {
                self.press_rows(&rows, y);
            }
        }
        self.track_press(mouse, frame.down);
        self.report_tip(frame);
    }

    fn report_tip(&mut self, frame: &mut Frame) {
        let (x, y) = frame.mouse;
        if !self.contains(x, y) || !frame.receives(self.id, x, y) {
            return;
        }
        if !target::under_into(&self.root, self.origin, self.within((x, y)), &mut self.scratch) {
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
        let Rect { x, y, w, h } = self.root.rect;
        self.enlarged(Rect::new(self.origin.0 + x, self.origin.1 + y, w, h + self.added_height))
    }

    fn corner(&self) -> (i32, i32) {
        (self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y)
    }

    fn enlarged(&self, rect: Rect) -> Rect {
        let ((left, top), by) = (self.corner(), self.magnified);
        Rect::new(left + (rect.x - left) * by, top + (rect.y - top) * by, rect.w * by, rect.h * by)
    }

    fn within(&self, (x, y): (i32, i32)) -> (i32, i32) {
        if self.magnified == 1 {
            return (x, y);
        }
        let ((left, top), by) = (self.corner(), self.magnified);
        (left + x.saturating_sub(left).div_euclid(by), top + y.saturating_sub(top).div_euclid(by))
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
            let by = (x - b.x, y - b.y);
            self.origin = (self.origin.0 + by.0, self.origin.1 + by.1);
            self.moved = (self.moved.0 + by.0, self.moved.1 + by.1);
        }
    }

    fn is_in_the_empty_corner(&self, x: i32, y: i32) -> bool {
        let bounds = self.bounds();
        self.empty_corner.is_some_and(|corner| corner.contains(x - bounds.x, y - bounds.y))
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.visible && self.bounds().contains(x, y) && !self.is_in_the_empty_corner(x, y) && self.reached(x, y)
    }

    fn reached(&self, x: i32, y: i32) -> bool {
        crate::desktop::reaches(self.id, x, y)
    }

    pub fn claim(&self, frame: &mut Frame, quads: std::ops::Range<usize>) {
        if self.visible {
            let pointer = self.pointer_at(frame.mouse.0, frame.mouse.1);
            let bounds = self.bounds();
            let mut bands = around(self.empty_corner.unwrap_or_default(), (bounds.w, bounds.h)).peekable();
            while let Some(band) = bands.next() {
                let quads = if bands.peek().is_none() { quads.clone() } else { 0..0 };
                frame.claim_window(self.id, self.context, Rect::new(bounds.x + band.x, bounds.y + band.y, band.w, band.h), pointer, quads);
            }
            if let Some(button) = self.close_button() {
                frame.closable(self.id, button);
            }
            frame.helped(self.id, self.help_button());
            if self.lets_clicks_through {
                frame.open_to_the_room(self.id);
                claim_parts(&self.root, (self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y), frame);
            }
        }
    }

    fn shown_rect(&self, is_wanted: impl Fn(&Node) -> bool) -> Option<Rect> {
        fn walk(node: &Node, origin: (i32, i32), is_wanted: &impl Fn(&Node) -> bool) -> Option<Rect> {
            if !node.visible {
                return None;
            }
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            if is_wanted(node) {
                return Some(r);
            }
            node.children.iter().find_map(|c| walk(c, (r.x, r.y), is_wanted))
        }
        walk(&self.root, self.origin, &is_wanted).map(|rect| self.enlarged(rect))
    }

    pub fn close_button(&self) -> Option<Rect> {
        self.shown_rect(|node| &*node.name == CLOSE_BUTTON || node.has_tag(CLOSE_TAG))
    }

    fn help_button(&self) -> Option<(Rect, &str)> {
        let page = self.root.var(HELP_PAGE).filter(|page| !page.is_empty())?;
        Some((self.shown_rect(|node| &*node.name == HELP_BUTTON)?, page))
    }

    pub fn set_help_page(&mut self, page: &str) {
        if self.root.var(HELP_PAGE).unwrap_or_default() != page {
            self.root.vars.insert(HELP_PAGE.into(), page.into());
        }
        self.show(HELP_BUTTON, !page.is_empty());
    }

    pub fn accepts(&self, frame: &Frame, x: i32, y: i32) -> bool {
        self.contains(x, y) && frame.topmost(self.id, x, y)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Vec<String>> {
        if !self.visible || !self.reached(x, y) {
            return None;
        }
        hit::under(&self.root, self.origin, self.within((x, y))).map(|path| hit::names(&self.root, &path))
    }

    fn element_at(&self, point: (i32, i32)) -> Option<&Node> {
        hit::under(&self.root, self.origin, self.within(point)).map(|path| scrollbar::at_path(&self.root, &path))
    }

    pub fn is_disabled_at(&self, x: i32, y: i32) -> bool {
        self.element_at((x, y)).is_some_and(|node| node.state == State::Disabled)
    }

    pub fn pointer_at(&self, x: i32, y: i32) -> Option<Pointer> {
        if !self.contains(x, y) {
            return None;
        }
        let Some(hit) = self.element_at((x, y)) else { return Some(Pointer::Arrow) };
        Some(match &*hit.kind {
            _ if hit.state == State::Disabled || hit.var("interactive_cursor_disabled") == Some("true") => Pointer::Arrow,
            "input" if hit.var("editable") == Some("false") => Pointer::Text,
            "input" | "password" => Pointer::Write,
            _ if target::shows_hand(hit) || self.scales_at(self.within((x, y))) => Pointer::Hand,
            _ => Pointer::Arrow,
        })
    }
}

#[cfg(test)]
mod tests;
