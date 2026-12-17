use super::Window;
use crate::layout::Node;
use crate::scrollbar::{self, Part, Range};
use crate::skin::{Rect, State};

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

pub(super) struct Hit {
    pub(super) bar: Vec<usize>,
    pub(super) target: Vec<usize>,
    pub(super) origin: (i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LiftDrag {
    bar: Vec<usize>,
    target: Vec<usize>,
    grab: i32,
}

impl Window {
    pub(super) fn scrollbar_under(&self, x: i32, y: i32) -> Option<Hit> {
        let mut bar = Vec::new();
        let parent_origin =
            locate_scrollbar(&self.root, (self.origin.0 + self.root.rect.x, self.origin.1 + self.root.rect.y), (x, y), &mut bar)?;
        let (&last, parent) = bar.split_last()?;
        let relative = scrollbar::target(scrollbar::at_path(&self.root, parent), last)?;
        let target = parent.iter().chain(&relative).copied().collect();
        Some(Hit { bar, target, origin: parent_origin })
    }

    pub(super) fn set_scroll(&mut self, target: &[usize], scroll: i32) {
        let node = scrollbar::at_path_mut(&mut self.root, target);
        if node.scroll != scroll {
            node.scroll = scroll;
            self.arrange();
        }
    }

    pub(super) fn press_scrollbar(&mut self, x: i32, y: i32) {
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

    pub(super) fn drag_lift(&mut self, drag: &LiftDrag, mouse_y: i32) {
        let bar = scrollbar::at_path(&self.root, &drag.bar);
        let Some(track) = bar.find("slider_track") else { return };
        let track_y = origin_of(&self.root, self.origin, &drag.bar).1 + track.rect.y;
        let range = Range::of(scrollbar::at_path(&self.root, &drag.target));
        if let Some(scroll) = scrollbar::drag(bar, drag.grab, mouse_y - track_y, range) {
            self.set_scroll(&drag.target, scroll);
        }
    }
}
