use crate::layout::Node;
use crate::paint::{TextSpec, text_spec};
use crate::param::{
    ALIGN_BOTTOM, ALIGN_CENTER, ALIGN_MIDDLE, ALIGN_RIGHT, DRAG_TRIGGER, EXPAND_TO_CHILDREN, H_CENTER, INPUT_PROCESSOR, REFLECT_H,
    REFLECT_V, RESIZE_TO_CHILDREN,
};
use crate::scrollbar::{self, Part, Range};
use crate::skin::{Rect, State};
use crate::text::TextStyles;

const INTERACTIVE: [&str; 6] = ["button", "container_button", "closebutton", "tab_container_button", "checkbox", "radiobutton"];

fn interactive(node: &Node) -> bool {
    INTERACTIVE.contains(&&*node.kind) || node.params & INPUT_PROCESSOR != 0
}

const ITEMLIST: &str = "_ITEMLIST";
const RESIZE_ON_ITEM_UPDATE: &str = "resize_on_item_update";
const ITEMGRID: &str = "_ITEMGRID";

const BUTTONS: [&str; 5] = ["button", "button_thick", "button_group_left", "button_group_center", "button_group_right"];
const BUTTON_TEXT: &str = "_BTN_TEXT";

fn fit_button(node: &mut Node) {
    if !BUTTONS.contains(&&*node.kind) {
        return;
    }
    let Some(label) = node.children.iter_mut().find(|c| &*c.name == BUTTON_TEXT && !c.caption.is_empty()) else { return };
    let (min, max) = node.width_limits;
    let width = label.rect.w.max(min);
    let width = if max > 0 { width.min(max) } else { width };
    label.rect.x = (width - label.rect.w) / 2;
    node.rect.w = width;
}

fn viewport(node: &Node) -> bool {
    node.has_tag(ITEMLIST) || node.has_tag(ITEMGRID) || node.scrolled
}

fn bind_scrollbars(node: &mut Node) {
    for i in 0..node.children.len() {
        if scrollbar::is_scrollbar(&node.children[i])
            && let Some(path) = scrollbar::target(node, i)
        {
            scrollbar::at_path_mut(node, &path).scrolled = true;
        }
    }
    node.children.iter_mut().for_each(bind_scrollbars);
}

fn sync_scrollbars(node: &mut Node) {
    for i in 0..node.children.len() {
        if !scrollbar::is_scrollbar(&node.children[i]) {
            continue;
        }
        let Some(path) = scrollbar::target(node, i) else { continue };
        let range = Range::of(scrollbar::at_path(node, &path));
        scrollbar::sync(&mut node.children[i], range);
    }
}

fn locate_scrollbar(node: &Node, origin: (i32, i32), point: (i32, i32), path: &mut Vec<usize>) -> Option<(i32, i32)> {
    for (i, child) in node.children.iter().enumerate().rev().filter(|(_, c)| c.visible) {
        let r = Rect::new(origin.0 + child.rect.x, origin.1 + child.rect.y, child.rect.w, child.rect.h);
        if !r.contains(point.0, point.1) {
            continue;
        }
        path.push(i);
        if scrollbar::is_scrollbar(child) {
            return Some(origin);
        }
        if let Some(found) = locate_scrollbar(child, (r.x, r.y), point, path) {
            return Some(found);
        }
        path.pop();
    }
    None
}

fn origin_of(root: &Node, origin: (i32, i32), path: &[usize]) -> (i32, i32) {
    let mut node = root;
    let mut o = (origin.0 + root.rect.x, origin.1 + root.rect.y);
    for &i in path {
        node = &node.children[i];
        o = (o.0 + node.rect.x, o.1 + node.rect.y);
    }
    o
}

struct Hit {
    bar: Vec<usize>,
    target: Vec<usize>,
    origin: (i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LiftDrag {
    bar: Vec<usize>,
    target: Vec<usize>,
    grab: i32,
}
const TEXT_GUTTER: i32 = 4;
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

fn realign(node: &mut Node, old: (i32, i32)) {
    let (dw, dh) = (node.rect.w - old.0, node.rect.h - old.1);
    match node.params & ALIGN_CENTER {
        ALIGN_CENTER => node.rect.x -= dw / 2,
        ALIGN_RIGHT => node.rect.x -= dw,
        _ => {}
    }
    match node.params & ALIGN_MIDDLE {
        ALIGN_MIDDLE => node.rect.y -= dh / 2,
        ALIGN_BOTTOM => node.rect.y -= dh,
        _ => {}
    }
}

fn arrange(node: &mut Node) {
    let old = (node.rect.w, node.rect.h);
    let width = node.rect.w;
    for i in 0..node.children.len() {
        let child = &mut node.children[i];
        let before = (child.rect.w, child.rect.h);
        arrange(child);
        if &*child.kind == "label" && child.params & H_CENTER == H_CENTER && child.rect.w > width {
            child.rect.x = 0;
            child.rect.w = width;
        }
        let dw = if child.params & REFLECT_H != 0 { child.rect.w - before.0 } else { 0 };
        let dh = if child.params & REFLECT_V != 0 && child.visible { child.rect.h - before.1 } else { 0 };
        if dw != 0 || dh != 0 {
            node.rect.w += dw;
            node.rect.h += dh;
            for (j, sibling) in node.children.iter_mut().enumerate() {
                if j != i {
                    sibling.follow_parent(dw, dh);
                }
            }
        }
    }
    let spacing = node.var("spacing").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    match &*node.kind {
        "itemlist" | "itemlist_vertical" => {
            let viewport = viewport(node);
            let mut y = if viewport { -node.scroll } else { 0 };
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.y = y;
                y += c.rect.h + spacing;
            }
            node.extent = (y - spacing + if viewport { node.scroll } else { 0 }).max(0);
            if !viewport {
                node.rect.h = node.extent;
            }
        }
        "itemlist_horizontal" | "tab_selector" => {
            let mut x = 0;
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.x = x;
                x += c.rect.w + spacing;
            }
            if &*node.kind == "itemlist_horizontal" {
                node.rect.w = (x - spacing).max(0);
            }
        }
        "boxsizer" => {
            let pad_x = node.var("padding_horizontal").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let pad_y = node.var("padding_vertical").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let mut x = pad_x;
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.x = x;
                c.rect.y = pad_y;
                x += c.rect.w + spacing;
            }
        }
        "itemgrid_vertical" => {
            let (width, top) = (node.rect.w, if viewport(node) { -node.scroll } else { 0 });
            let (mut x, mut y, mut row) = (0, top, 0);
            for c in node.children.iter_mut().filter(|c| c.visible) {
                if x > 0 && x + c.rect.w > width {
                    x = 0;
                    y += row + spacing;
                    row = 0;
                }
                c.rect.x = x;
                c.rect.y = y;
                x += c.rect.w + spacing;
                row = row.max(c.rect.h);
            }
            node.extent = (y + row - top).max(0);
            if !viewport(node) && node.var(RESIZE_ON_ITEM_UPDATE) == Some("true") {
                node.rect.h = node.extent;
            }
        }
        _ => {}
    }
    sync_scrollbars(node);
    let accommodates =
        !matches!(&*node.kind, "itemlist" | "itemlist_vertical" | "itemlist_horizontal" | "tab_selector" | "itemgrid_vertical");
    if accommodates && node.params & EXPAND_TO_CHILDREN != 0 {
        let bottom = node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0);
        let right = node.children.iter().filter(|c| c.visible).map(|c| c.rect.x + c.rect.w).max().unwrap_or(0);
        if node.params & RESIZE_TO_CHILDREN == RESIZE_TO_CHILDREN && right > 0 {
            node.rect.w = right;
            node.rect.h = bottom;
        } else {
            node.rect.h = node.rect.h.max(bottom);
            node.rect.w = node.rect.w.max(right);
        }
    }
    realign(node, old);
}

fn find<'a>(node: &'a Node, origin: (i32, i32), point: (i32, i32), path: &mut Vec<&'a str>) -> bool {
    if !node.visible {
        return false;
    }
    let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let inside = point.0 >= r.x && point.1 >= r.y && point.0 < r.x + r.w && point.1 < r.y + r.h;
    path.push(&node.name);
    for child in node.children.iter().rev() {
        if find(child, (r.x, r.y), point, path) {
            return true;
        }
    }
    if inside && interactive(node) {
        return true;
    }
    path.pop();
    false
}

fn set_states(node: &mut Node, target: Option<&[String]>, depth: usize, state: State) {
    let on_path = target.is_some_and(|t| t.get(depth).is_some_and(|n| *n == *node.name));
    if matches!(node.state, State::Disabled | State::Selected) {
        return;
    }
    node.state = if on_path && target.is_some_and(|t| t.len() == depth + 1) { state } else { State::Default };
    for c in &mut node.children {
        set_states(c, if on_path { target } else { None }, depth + 1, state);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    #[default]
    Arrow,
    Hand,
    Text,
}

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub rects: Vec<Rect>,
    pub mouse: (i32, i32),
    pub pointer: Pointer,
    pub down: bool,
    pub pressed: Option<(i32, i32)>,
    last: Vec<Rect>,
}

impl Frame {
    pub fn begin(&mut self) {
        self.last = std::mem::take(&mut self.rects);
        self.pointer = Pointer::Arrow;
    }

    pub fn end(&mut self) {
        self.pressed = None;
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.down = true;
        self.pressed = Some((x, y));
    }

    pub fn release(&mut self) {
        self.down = false;
    }

    fn receives(&self, bounds: Rect, x: i32, y: i32) -> bool {
        self.last.iter().rev().find(|r| r.contains(x, y)).is_none_or(|r| *r == bounds)
    }

    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.rects.iter().any(|r| r.contains(x, y))
    }

    pub fn topmost(&self, rect: Rect, x: i32, y: i32) -> bool {
        self.rects.iter().rev().find(|r| r.contains(x, y)).is_none_or(|r| *r == rect)
    }

    pub fn claim_rect(&mut self, rect: Rect, pointer: Pointer) {
        self.rects.push(rect);
        let (x, y) = self.mouse;
        if x >= rect.x && y >= rect.y && x < rect.x + rect.w && y < rect.y + rect.h {
            self.pointer = pointer;
        }
    }

    pub fn claim(&mut self, window: &Window) {
        if !window.visible {
            return;
        }
        self.rects.push(window.bounds());
        if let Some(pointer) = window.pointer_at(self.mouse.0, self.mouse.1) {
            self.pointer = pointer;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Window {
    pub root: Node,
    pub origin: (i32, i32),
    pub visible: bool,
    lift: Option<LiftDrag>,
}

impl Window {
    pub fn new(root: Node) -> Self {
        Self { root, origin: (0, 0), visible: true, lift: None }
    }

    pub fn node_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.root.find_mut(name)
    }

    pub fn show(&mut self, name: &str, visible: bool) {
        if let Some(n) = self.root.find_mut(name) {
            n.visible = visible;
        }
    }

    pub fn caption(&mut self, name: &str, text: impl Into<String>) {
        if let Some(n) = self.root.find_mut(name) {
            n.caption = text.into();
        }
    }

    pub fn enable(&mut self, name: &str, enabled: bool) {
        if let Some(n) = self.root.find_mut(name) {
            n.state = if enabled { State::Default } else { State::Disabled };
        }
    }

    pub fn select(&mut self, name: &str, selected: bool) {
        if let Some(n) = self.root.find_mut(name) {
            n.state = if selected { State::Selected } else { State::Default };
        }
    }

    pub fn rect_of(&self, name: &str) -> Option<Rect> {
        fn walk(node: &Node, origin: (i32, i32), name: &str) -> Option<Rect> {
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            if &*node.name == name {
                return Some(r);
            }
            node.children.iter().find_map(|c| walk(c, (r.x, r.y), name))
        }
        walk(&self.root, self.origin, name)
    }

    pub fn node_at(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(&self.root, |node, name| node.find(name))
    }

    pub fn node_at_mut(&mut self, path: &[&str]) -> Option<&mut Node> {
        path.iter().try_fold(&mut self.root, |node, name| node.find_mut(name))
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
        walk(&self.root, self.origin, path)
    }

    pub fn autosize(&mut self, styles: &TextStyles, measure: &mut impl FnMut(&str, &TextSpec, Option<i32>) -> (i32, i32)) {
        fn walk(node: &mut Node, styles: &TextStyles, measure: &mut impl FnMut(&str, &TextSpec, Option<i32>) -> (i32, i32)) {
            for child in &mut node.children {
                walk(child, styles, measure);
            }
            fit_button(node);
            let sized = &*node.kind == "label"
                || (matches!(&*node.kind, "text" | "formatted_text" | "link")
                    && matches!(node.var("auto_size"), Some("left" | "right" | "center")));
            if !sized || node.caption.is_empty() {
                return;
            }
            if node.var("word_wrap") == Some("true") {
                let spec = text_spec(node, styles);
                let [left, top, right, bottom] = node.margins;
                let (_, h) = measure(&node.caption, &spec, Some(node.rect.w - left - right - TEXT_GUTTER));
                node.rect.h = h + TEXT_GUTTER + top + bottom;
                return;
            }
            let [left, top, right, bottom] = node.margins;
            let (width, height) = {
                let spec = text_spec(node, styles);
                let (w, h) = measure(&node.caption, &spec, None);
                (w + TEXT_GUTTER + left + right, h + TEXT_GUTTER + top + bottom)
            };
            node.rect.h = node.rect.h.max(height);
            let (min, max) = node.width_limits;
            let width = width.max(min);
            let width = if max > 0 { width.min(max) } else { width };
            let old = node.rect.w;
            let centered_label = &*node.kind == "label" && node.params & H_CENTER == H_CENTER;
            let anchor = match node.params & ALIGN_CENTER {
                ALIGN_CENTER => Some("center"),
                ALIGN_RIGHT => Some("right"),
                _ if centered_label => Some("center"),
                _ => node.var("auto_size"),
            };
            match anchor {
                Some("right") => node.rect.x += old - width,
                Some("center") => node.rect.x += (old - width) / 2,
                _ => {}
            }
            node.rect.w = width;
        }
        walk(&mut self.root, styles, measure);
        self.arrange();
    }

    pub fn scroll_at(&mut self, x: i32, y: i32, delta: i32) -> bool {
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
        fn walk(node: &Node, origin: (i32, i32), point: (i32, i32)) -> bool {
            if !node.visible {
                return false;
            }
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            let inside = point.0 >= r.x && point.1 >= r.y && point.0 < r.x + r.w && point.1 < r.y + r.h;
            (inside && node.params & DRAG_TRIGGER == DRAG_TRIGGER) || node.children.iter().any(|c| walk(c, (r.x, r.y), point))
        }
        self.visible && walk(&self.root, self.origin, (x, y))
    }

    pub fn arrange(&mut self) {
        bind_scrollbars(&mut self.root);
        arrange(&mut self.root);
    }

    pub fn pointer(&mut self, frame: &Frame) {
        if !self.visible {
            self.lift = None;
            return;
        }
        if let Some(drag) = self.lift.clone() {
            if frame.down {
                self.drag_lift(&drag, frame.mouse.1);
            } else {
                self.lift = None;
            }
        }
        if let Some((x, y)) = frame.pressed
            && frame.receives(self.bounds(), x, y)
        {
            self.press_scrollbar(x, y);
        }
    }

    fn scrollbar_under(&self, x: i32, y: i32) -> Option<Hit> {
        let mut bar = Vec::new();
        let parent_origin =
            locate_scrollbar(&self.root, (self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y), (x, y), &mut bar)?;
        let (&last, parent) = bar.split_last()?;
        let relative = scrollbar::target(scrollbar::at_path(&self.root, parent), last)?;
        let target = parent.iter().chain(&relative).copied().collect();
        Some(Hit { bar, target, origin: parent_origin })
    }

    fn set_scroll(&mut self, target: &[usize], scroll: i32) {
        let node = scrollbar::at_path_mut(&mut self.root, target);
        if node.scroll != scroll {
            node.scroll = scroll;
            self.arrange();
        }
    }

    fn press_scrollbar(&mut self, x: i32, y: i32) {
        let Some(Hit { bar, target, origin }) = self.scrollbar_under(x, y) else { return };
        let node = scrollbar::at_path(&self.root, &bar);
        if node.state == State::Disabled {
            return;
        }
        let range = Range::of(scrollbar::at_path(&self.root, &target));
        match scrollbar::part(node, origin, (x, y)) {
            Some(Part::Lift { grab }) => self.lift = Some(LiftDrag { bar, target, grab }),
            Some(part) => {
                if let Some(scroll) = scrollbar::press(node, part, range) {
                    self.set_scroll(&target, scroll);
                }
            }
            None => {}
        }
    }

    fn drag_lift(&mut self, drag: &LiftDrag, mouse_y: i32) {
        let bar = scrollbar::at_path(&self.root, &drag.bar);
        let Some(track) = bar.find("slider_track") else { return };
        let track_y = origin_of(&self.root, self.origin, &drag.bar).1 + track.rect.y;
        let range = Range::of(scrollbar::at_path(&self.root, &drag.target));
        if let Some(scroll) = scrollbar::drag(bar, drag.grab, mouse_y - track_y, range) {
            self.set_scroll(&drag.target, scroll);
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y, self.root.rect.w, self.root.rect.h)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.visible && self.bounds().contains(x, y)
    }

    pub fn accepts(&self, frame: &Frame, x: i32, y: i32) -> bool {
        self.contains(x, y) && frame.topmost(self.bounds(), x, y)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Vec<String>> {
        if !self.visible {
            return None;
        }
        let mut path = Vec::new();
        find(&self.root, self.origin, (x, y), &mut path).then(|| path.into_iter().map(str::to_string).collect())
    }

    pub fn pointer_at(&self, x: i32, y: i32) -> Option<Pointer> {
        if !self.contains(x, y) {
            return None;
        }
        let Some(path) = self.hit(x, y) else { return Some(Pointer::Arrow) };
        let target = path.last().and_then(|name| self.root.find(name));
        Some(match target {
            Some(n) if &*n.kind == "input" => Pointer::Text,
            Some(n) if n.state == State::Disabled => Pointer::Arrow,
            _ => Pointer::Hand,
        })
    }

    pub fn hover(&mut self, x: i32, y: i32, pressed: bool) {
        let target = self.hit(x, y);
        let state = if pressed { State::Pressed } else { State::Hovering };
        set_states(&mut self.root, target.as_deref(), 0, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;

    const XML: &str = r#"<layout name="menu"><window><container x="0" y="0" width="100" height="200" params="0" style="0" name="root"><children>
        <itemlist x="0" y="10" width="100" height="150" params="0" style="0" name="buttons"><children>
          <container x="0" y="0" width="100" height="26" params="0" style="0" name="sit"><children>
            <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
          <container x="0" y="27" width="100" height="26" params="0" style="0" name="stand"><children>
            <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
          <container x="0" y="54" width="100" height="26" params="0" style="0" name="wave"><children>
            <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
        </children></itemlist></children></container></window></layout>"#;

    #[test]
    fn viewport_lists_scroll_within_their_content() {
        let xml = r#"<layout><window><itemlist_vertical x="0" y="0" width="50" height="20" params="0" style="0" name="list" tags="_ITEMLIST"><children>
            <region x="0" y="0" width="50" height="15" params="0" style="0" name="a"/>
            <region x="0" y="0" width="50" height="15" params="0" style="0" name="b"/>
            <region x="0" y="0" width="50" height="15" params="0" style="0" name="c"/>
        </children></itemlist_vertical></window></layout>"#;
        let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
        w.arrange();
        assert_eq!((w.root.rect.h, w.root.extent), (20, 45));
        assert!(w.scroll_at(10, 10, 100));
        assert_eq!(w.root.scroll, 25);
        assert_eq!(w.root.find_mut("b").unwrap().rect.y, 15 - 25);
        assert!(!w.scroll_at(10, 30, 5));
    }

    #[test]
    fn stacks_visible_items_and_hits_named_buttons() {
        let mut w = Window::new(Layout::parse(XML, |_| None).unwrap().root);
        w.origin = (50, 50);
        w.show("stand", false);
        w.arrange();
        assert_eq!(w.root.find_mut("wave").unwrap().rect.y, 26);
        assert_eq!(w.root.find_mut("buttons").unwrap().rect.h, 52);
        let path = w.hit(60, 50 + 10 + 30).unwrap();
        assert_eq!(path, vec!["root", "buttons", "wave", "button"]);
        assert!(w.hit(60, 50 + 5).is_none());
        w.hover(60, 50 + 10 + 30, false);
        assert_eq!(w.root.find_mut("wave").unwrap().children[0].state, State::Hovering);
        assert_eq!(w.root.find_mut("sit").unwrap().children[0].state, State::Default);
    }
}
