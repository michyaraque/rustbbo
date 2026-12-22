use super::Window;
use crate::layout::Node;
use crate::skin::{Rect, State};

fn at_path_mut<'a>(node: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    path.iter().try_fold(node, |n, &i| n.children.get_mut(i))
}

pub(super) fn rect_at(root: &Node, origin: (i32, i32), path: &[usize]) -> Option<Rect> {
    let mut node = root;
    let mut r = Rect::new(origin.0 + root.rect.x, origin.1 + root.rect.y, root.rect.w, root.rect.h);
    for &i in path {
        node = node.children.get(i)?;
        r = Rect::new(r.x + node.rect.x, r.y + node.rect.y, node.rect.w, node.rect.h);
    }
    Some(r)
}

impl Window {
    pub(super) fn press_down(&mut self, target: Option<Vec<usize>>) {
        self.release_press(false);
        let Some(path) = target else { return };
        if let Some(node) = at_path_mut(&mut self.root, &path)
            && matches!(node.state, State::Default | State::Hovering)
        {
            self.pressed = Some((path, node.state));
            node.state = State::Pressed;
        }
    }

    pub(super) fn track_press(&mut self, mouse: (i32, i32), down: bool) {
        let Some((path, _)) = self.pressed.as_ref() else { return };
        let over = rect_at(&self.root, self.origin, path).is_some_and(|r| r.contains(mouse.0, mouse.1));
        if !down || !over {
            self.release_press(!over);
            return;
        }
        if let Some(node) = at_path_mut(&mut self.root, path)
            && matches!(node.state, State::Default | State::Hovering)
        {
            node.state = State::Pressed;
        }
    }

    fn release_press(&mut self, out: bool) {
        let Some((path, before)) = self.pressed.take() else { return };
        if let Some(node) = at_path_mut(&mut self.root, &path)
            && node.state == State::Pressed
        {
            node.state = if out { State::Default } else { before };
        }
    }
}
