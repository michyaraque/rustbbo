use ui::layout::Node;
use ui::window::{Frame, Window};

use crate::host::{Event, State};

const CONTENT: &str = "_CONTENT";

pub struct Dialog {
    pub window: Window,
    grab: Option<(i32, i32)>,
}

impl Dialog {
    pub fn new(window: Window) -> Self {
        Self { window, grab: None }
    }

    pub fn open(mut window: Window, state: &mut State) -> Self {
        if let Some(boot) = state.boot.as_ref() {
            crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        }
        state.ui.activate(window.id());
        Self::new(window)
    }

    pub fn clicked(&mut self, frame: &Frame, event: &Event) -> Option<Vec<String>> {
        match *event {
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if self.window.accepts(frame, x, y) && self.window.drag_handle(x, y) {
                    self.grab = Some((x - self.window.origin.0, y - self.window.origin.1));
                }
                None
            }
            Event::Release { .. } => {
                self.grab = None;
                None
            }
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some((dx, dy)) = self.grab {
                    self.window.origin = (x - dx, y - dy);
                }
                self.window.hover(x, y, false);
                None
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                self.window.accepts(frame, x, y).then(|| self.window.hit(x, y)).flatten()
            }
            _ => None,
        }
    }
}

fn visible_extent(node: &Node) -> Option<(i32, i32)> {
    let corners =
        node.children.iter().filter(|child| child.visible).map(|child| (child.rect.x + child.rect.w, child.rect.y + child.rect.h));
    corners.reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
}

pub fn fit_to_content(window: &mut Window) {
    let root = &mut window.root;
    let Some(index) = root.children.iter().position(|child| child.has_tag(CONTENT)) else { return };
    let content = &mut root.children[index];
    let Some((width, height)) = visible_extent(content) else { return };
    let (dw, dh) = (width - content.rect.w, height - content.rect.h);
    (content.rect.w, content.rect.h) = (width, height);
    root.rect.w += dw;
    root.rect.h += dh;
    let size = (root.rect.w, root.rect.h);
    for (at, child) in root.children.iter_mut().enumerate() {
        if at != index {
            child.follow_parent(dw, dh, size);
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::param::{H_STRETCH, V_MOVE};
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn the_frame_shrinks_around_its_visible_content() {
        let node = |x, y, w, h| Node { rect: Rect::new(x, y, w, h), ..Node::default() };
        let hidden = Node { visible: false, ..node(0, 40, 90, 60) };
        let content = Node { tags: vec![CONTENT.into()], children: vec![node(0, 0, 80, 40), hidden], ..node(3, 36, 94, 100) };
        let title = Node { params: H_STRETCH, ..node(0, 0, 100, 30) };
        let footer = Node { params: V_MOVE, ..node(0, 136, 10, 3) };
        let mut window = Window::new(Node { children: vec![title, content, footer], ..node(0, 0, 100, 139) });
        fit_to_content(&mut window);
        assert_eq!((window.root.rect.w, window.root.rect.h), (86, 79));
        assert_eq!((window.root.children[0].rect.w, window.root.children[2].rect.y), (86, 76));
        assert_eq!(window.root.children[1].children[0].rect, Rect::new(0, 0, 80, 40));
    }
}
