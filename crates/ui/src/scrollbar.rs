use crate::expand::INTERNAL;
use crate::layout::Node;
use crate::skin::{Rect, State};

pub const STEP: i32 = 15;
const MIN_LIFT: i32 = 12;
const VERTICAL: &str = "scrollbar_vertical";
const TRACK: &str = "slider_track";
const LIFT: &str = "slider_bar";
const INCREMENT: &str = "increment";
const DECREMENT: &str = "decrement";
const TARGET: &str = "scrollable";

pub fn is_scrollbar(node: &Node) -> bool {
    &*node.kind == VERTICAL
}

pub fn is_lift(node: &Node) -> bool {
    matches!(&*node.kind, "scrollbar_slider_bar_vertical" | "scrollbar_slider_bar_horizontal")
}

pub fn is_scrollable(node: &Node) -> bool {
    node.kind.starts_with("itemlist") || node.kind.starts_with("itemgrid")
}

fn find_path(node: &Node, name: &str, skip: usize, path: &mut Vec<usize>) -> bool {
    for (i, child) in node.children.iter().enumerate() {
        if i == skip && path.is_empty() {
            continue;
        }
        path.push(i);
        if (&*child.name == name && is_scrollable(child)) || find_path(child, name, usize::MAX, path) {
            return true;
        }
        path.pop();
    }
    false
}

pub fn target(parent: &Node, bar: usize) -> Option<Vec<usize>> {
    if let Some(name) = parent.children[bar].var(TARGET) {
        let mut path = Vec::new();
        if find_path(parent, name, bar, &mut path) {
            return Some(path);
        }
    }
    if is_scrollable(parent) {
        return Some(Vec::new());
    }
    parent.children.iter().position(is_scrollable).map(|i| vec![i])
}

pub fn at_path<'a>(node: &'a Node, path: &[usize]) -> &'a Node {
    path.iter().fold(node, |n, &i| &n.children[i])
}

pub fn at_path_mut<'a>(node: &'a mut Node, path: &[usize]) -> &'a mut Node {
    path.iter().fold(node, |n, &i| &mut n.children[i])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub visible: i32,
    pub extent: i32,
    pub scroll: i32,
}

impl Range {
    pub fn of(node: &Node) -> Self {
        Self { visible: node.rect.h, extent: node.extent, scroll: node.scroll }
    }

    pub fn max(self) -> i32 {
        (self.extent - self.visible).max(0)
    }

    pub fn by(self, delta: i32) -> i32 {
        (self.scroll + delta).clamp(0, self.max())
    }
}

fn set_enabled(node: &mut Node, enabled: bool) {
    match (enabled, node.state) {
        (false, _) => node.state = State::Disabled,
        (true, State::Disabled) => node.state = State::Default,
        _ => {}
    }
    for child in node.children.iter_mut().filter(|c| c.has_tag(INTERNAL)) {
        set_enabled(child, enabled);
    }
}

pub fn sync(bar: &mut Node, range: Range) {
    set_enabled(bar, range.max() > 0);
    let Some(track) = bar.find_mut(TRACK) else { return };
    let track_h = track.rect.h;
    let Some(lift) = track.find_mut(LIFT) else { return };
    let ratio = if range.extent > 0 { (range.visible as f32 / range.extent as f32).min(1.0) } else { 1.0 };
    let h = ((ratio * track_h as f32) as i32).clamp(MIN_LIFT.min(track_h), track_h);
    let y = if range.max() > 0 { ((range.scroll as f32 / range.max() as f32) * (track_h - h) as f32).round() as i32 } else { 0 };
    let width = lift.rect.w;
    lift.rect.y = y;
    lift.resize(width, h);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Decrement,
    Increment,
    Track { y: i32 },
    Lift { grab: i32 },
}

pub fn part(bar: &Node, origin: (i32, i32), point: (i32, i32)) -> Option<Part> {
    let inside = |n: &Node, o: (i32, i32)| Rect::new(o.0 + n.rect.x, o.1 + n.rect.y, n.rect.w, n.rect.h).contains(point.0, point.1);
    let o = (origin.0 + bar.rect.x, origin.1 + bar.rect.y);
    let child = bar.children.iter().find(|c| c.visible && inside(c, o))?;
    match &*child.name {
        DECREMENT => Some(Part::Decrement),
        INCREMENT => Some(Part::Increment),
        TRACK => {
            let to = (o.0 + child.rect.x, o.1 + child.rect.y);
            let lift = child.find(LIFT)?;
            let local = point.1 - to.1;
            if inside(lift, to) { Some(Part::Lift { grab: local - lift.rect.y }) } else { Some(Part::Track { y: local }) }
        }
        _ => None,
    }
}

pub fn press(bar: &Node, part: Part, range: Range) -> Option<i32> {
    match part {
        Part::Decrement => Some(range.by(-STEP)),
        Part::Increment => Some(range.by(STEP)),
        Part::Track { y } => {
            let lift = bar.find(TRACK)?.find(LIFT)?;
            let page = range.visible - STEP;
            if y < lift.rect.y {
                Some(range.by(-page))
            } else if y > lift.rect.y + lift.rect.h {
                Some(range.by(page))
            } else {
                None
            }
        }
        Part::Lift { .. } => None,
    }
}

pub fn drag(bar: &Node, grab: i32, track_y: i32, range: Range) -> Option<i32> {
    let track = bar.find(TRACK)?;
    let lift = track.find(LIFT)?;
    let free = track.rect.h - lift.rect.h;
    if free <= 0 {
        return None;
    }
    let y = (track_y - grab).clamp(0, free);
    Some(((y as f32 / free as f32) * range.max() as f32).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Node {
        let lift =
            Node { kind: "scrollbar_slider_bar_vertical".into(), name: LIFT.into(), rect: Rect::new(0, 0, 17, 24), ..Node::default() };
        let track = Node {
            kind: "scrollbar_slider_track_vertical".into(),
            name: TRACK.into(),
            rect: Rect::new(0, 16, 17, 100),
            tags: vec![INTERNAL.into()],
            children: vec![Node { tags: vec![INTERNAL.into()], ..lift }],
            ..Node::default()
        };
        let button =
            |name: &str, y| Node { name: name.into(), rect: Rect::new(0, y, 17, 16), tags: vec![INTERNAL.into()], ..Node::default() };
        Node {
            kind: VERTICAL.into(),
            rect: Rect::new(200, 0, 17, 132),
            children: vec![button(DECREMENT, 0), track, button(INCREMENT, 116)],
            ..Node::default()
        }
    }

    #[test]
    fn lift_follows_the_visible_share_and_scroll() {
        let mut b = bar();
        sync(&mut b, Range { visible: 100, extent: 400, scroll: 150 });
        let lift = b.find(LIFT).unwrap();
        assert_eq!((lift.rect.h, lift.rect.y), (25, 38));
        assert_eq!(b.state, State::Default);
    }

    #[test]
    fn content_that_fits_disables_every_internal_part() {
        let mut b = bar();
        sync(&mut b, Range { visible: 100, extent: 80, scroll: 0 });
        assert_eq!(b.state, State::Disabled);
        assert!(b.children.iter().all(|c| c.state == State::Disabled));
        assert_eq!(b.find(LIFT).unwrap().state, State::Disabled);
        sync(&mut b, Range { visible: 100, extent: 300, scroll: 0 });
        assert_eq!(b.find(LIFT).unwrap().state, State::Default);
    }

    #[test]
    fn buttons_step_and_the_track_pages_like_the_reference() {
        let mut b = bar();
        let range = Range { visible: 100, extent: 400, scroll: 150 };
        sync(&mut b, range);
        assert_eq!(press(&b, Part::Decrement, range), Some(135));
        assert_eq!(press(&b, Part::Increment, range), Some(165));
        assert_eq!(press(&b, Part::Track { y: 5 }, range), Some(65));
        assert_eq!(press(&b, Part::Track { y: 90 }, range), Some(235));
        assert_eq!(press(&b, Part::Increment, Range { scroll: 295, ..range }), Some(300));
    }

    #[test]
    fn parts_are_found_under_the_pointer() {
        let mut b = bar();
        sync(&mut b, Range { visible: 100, extent: 400, scroll: 0 });
        assert_eq!(part(&b, (0, 0), (205, 5)), Some(Part::Decrement));
        assert_eq!(part(&b, (0, 0), (205, 120)), Some(Part::Increment));
        assert_eq!(part(&b, (0, 0), (205, 20)), Some(Part::Lift { grab: 4 }));
        assert_eq!(part(&b, (0, 0), (205, 90)), Some(Part::Track { y: 74 }));
    }

    #[test]
    fn dragging_the_lift_maps_its_free_travel_to_the_scroll_range() {
        let mut b = bar();
        let range = Range { visible: 100, extent: 400, scroll: 0 };
        sync(&mut b, range);
        assert_eq!(drag(&b, 0, 75, range), Some(300));
        assert_eq!(drag(&b, 0, 0, range), Some(0));
        assert_eq!(drag(&b, 5, 42, range), Some(148));
    }

    #[test]
    fn targets_resolve_by_name_then_parent_then_sibling() {
        let list = |name: &str| Node { kind: "itemlist_vertical".into(), name: name.into(), ..Node::default() };
        let mut named = bar();
        named.vars.insert(TARGET.into(), "wanted".into());
        let parent =
            Node { children: vec![list("other"), Node { children: vec![list("wanted")], ..Node::default() }, named], ..Node::default() };
        assert_eq!(target(&parent, 2), Some(vec![1, 0]));
        let parent = Node { children: vec![Node::default(), list("x"), bar()], ..Node::default() };
        assert_eq!(target(&parent, 2), Some(vec![1]));
    }

    #[test]
    fn windows_scroll_their_lists_from_the_bound_scrollbar() {
        use crate::window::{Frame, Window};
        let items: Vec<Node> = (0..20).map(|_| Node { rect: Rect::new(0, 0, 100, 20), ..Node::default() }).collect();
        let list = Node {
            kind: "itemlist_vertical".into(),
            name: "rows".into(),
            rect: Rect::new(0, 0, 200, 100),
            children: items,
            ..Node::default()
        };
        let mut b = bar();
        b.vars.insert(TARGET.into(), "rows".into());
        b.rect = Rect::new(200, 0, 17, 132);
        let root = Node { rect: Rect::new(0, 0, 217, 132), children: vec![list, b], ..Node::default() };
        let mut window = Window::new(root);
        window.arrange();
        let scroll = |w: &Window| w.root.children[0].scroll;
        let mut frame = Frame::default();
        frame.press(205, 120);
        window.pointer(&mut frame);
        frame.end();
        frame.release();
        assert_eq!(scroll(&window), STEP);
        assert_eq!(window.root.children[0].children[0].rect.y, -STEP);
        frame.press(205, 100);
        window.pointer(&mut frame);
        frame.end();
        frame.release();
        assert_eq!(scroll(&window), STEP + 100 - STEP);
        let lift_y = 16 + window.root.find(LIFT).unwrap().rect.y;
        frame.press(205, lift_y + 2);
        window.pointer(&mut frame);
        frame.end();
        frame.mouse = (205, 1000);
        window.pointer(&mut frame);
        assert_eq!(scroll(&window), 300);
        frame.release();
        window.pointer(&mut frame);
        frame.mouse = (205, 0);
        window.pointer(&mut frame);
        assert_eq!(scroll(&window), 300);
    }
}
