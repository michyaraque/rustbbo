use crate::layout::Node;
use crate::skin::{Rect, State};

const STEP: i32 = 15;
const MIN_LIFT: i32 = 12;
const TRACK: &str = "slider_track";
const LIFT: &str = "slider_bar";
const INCREMENT: &str = "increment";
const DECREMENT: &str = "decrement";
const INTERNAL: &str = "_INTERNAL";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HRange {
    pub visible: i32,
    pub extent: i32,
    pub scroll: i32,
}

impl HRange {
    pub fn max(self) -> i32 {
        (self.extent - self.visible).max(0)
    }

    pub fn clamp(self, scroll: i32) -> i32 {
        scroll.clamp(0, self.max())
    }

    pub fn centered(self) -> i32 {
        self.max() / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HPart {
    Decrement,
    Increment,
    Track { x: i32 },
    Lift { grab: i32 },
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

pub fn sync(bar: &mut Node, range: HRange) {
    set_enabled(bar, range.max() > 0);
    let Some(track) = bar.find_mut(TRACK) else { return };
    let track_w = track.rect.w;
    let Some(lift) = track.find_mut(LIFT) else { return };
    let ratio = if range.extent > 0 { (range.visible as f32 / range.extent as f32).min(1.0) } else { 1.0 };
    let w = ((ratio * track_w as f32) as i32).clamp(MIN_LIFT.min(track_w), track_w);
    let x = if range.max() > 0 { ((range.scroll as f32 / range.max() as f32) * (track_w - w) as f32).round() as i32 } else { 0 };
    let height = lift.rect.h;
    lift.rect.x = x;
    lift.resize(w, height);
}

pub fn part(bar: &Node, origin: (i32, i32), point: (i32, i32)) -> Option<HPart> {
    let inside = |n: &Node, o: (i32, i32)| Rect::new(o.0 + n.rect.x, o.1 + n.rect.y, n.rect.w, n.rect.h).contains(point.0, point.1);
    let o = (origin.0 + bar.rect.x, origin.1 + bar.rect.y);
    let child = bar.children.iter().find(|c| c.visible && inside(c, o))?;
    match &*child.name {
        DECREMENT => Some(HPart::Decrement),
        INCREMENT => Some(HPart::Increment),
        TRACK => {
            let to = (o.0 + child.rect.x, o.1 + child.rect.y);
            let lift = child.find(LIFT)?;
            let local = point.0 - to.0;
            if inside(lift, to) { Some(HPart::Lift { grab: local - lift.rect.x }) } else { Some(HPart::Track { x: local }) }
        }
        _ => None,
    }
}

pub fn press(bar: &Node, part: HPart, range: HRange) -> Option<i32> {
    match part {
        HPart::Decrement => Some(range.clamp(range.scroll - STEP)),
        HPart::Increment => Some(range.clamp(range.scroll + STEP)),
        HPart::Track { x } => {
            let lift = bar.find(TRACK)?.find(LIFT)?;
            let page = range.visible - STEP;
            if x < lift.rect.x {
                Some(range.clamp(range.scroll - page))
            } else if x > lift.rect.x + lift.rect.w {
                Some(range.clamp(range.scroll + page))
            } else {
                None
            }
        }
        HPart::Lift { .. } => None,
    }
}

pub fn drag(bar: &Node, grab: i32, track_x: i32, range: HRange) -> Option<i32> {
    let track = bar.find(TRACK)?;
    let lift = track.find(LIFT)?;
    let free = track.rect.w - lift.rect.w;
    if free <= 0 {
        return None;
    }
    let x = (track_x - grab).clamp(0, free);
    Some(((x as f32 / free as f32) * range.max() as f32).round() as i32)
}

pub fn track_origin(bar: &Node, origin: (i32, i32)) -> Option<i32> {
    bar.find(TRACK).map(|t| origin.0 + bar.rect.x + t.rect.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Node {
        let child = |name: &str, x: i32, w: i32, children: Vec<Node>| Node {
            name: name.into(),
            rect: Rect::new(x, 0, w, 17),
            tags: vec![INTERNAL.into()],
            children,
            ..Node::default()
        };
        let lift = child(LIFT, 0, 24, Vec::new());
        Node {
            name: "bar".into(),
            rect: Rect::new(0, 0, 132, 17),
            children: vec![child(DECREMENT, 0, 16, Vec::new()), child(TRACK, 16, 100, vec![lift]), child(INCREMENT, 116, 16, Vec::new())],
            ..Node::default()
        }
    }

    #[test]
    fn the_lift_tracks_the_scroll_position() {
        let mut b = bar();
        let range = HRange { visible: 100, extent: 400, scroll: 300 };
        sync(&mut b, range);
        let lift = b.find(LIFT).unwrap();
        assert_eq!((lift.rect.x, lift.rect.w), (75, 25));
        assert_eq!(part(&b, (0, 0), (5, 5)), Some(HPart::Decrement));
        assert_eq!(part(&b, (0, 0), (20, 5)), Some(HPart::Track { x: 4 }));
        assert_eq!(press(&b, HPart::Track { x: 4 }, range), Some(215));
        assert_eq!(press(&b, HPart::Increment, range), Some(300));
        assert_eq!(drag(&b, 0, 0, range), Some(0));
        sync(&mut b, HRange { visible: 100, extent: 50, scroll: 0 });
        assert_eq!(b.state, State::Disabled);
    }
}
