use ui::desktop::Frame;
use ui::layout::Node;
use ui::window::Window;

use crate::host::{Ctx, Event, Focus};

const CONTENT: &str = "_CONTENT";
const CARET: &str = "caret";

pub struct Dialog {
    pub window: Window,
    grab: Option<(i32, i32)>,
    placed: bool,
}

impl Dialog {
    pub fn new(window: Window) -> Self {
        Self { window, grab: None, placed: false }
    }

    pub fn at(mut window: Window, origin: (i32, i32), frame: &mut Frame) -> Self {
        window.origin = origin;
        frame.activate(window.id());
        Self { window, grab: None, placed: true }
    }

    pub fn place(&mut self, ctx: &mut Ctx) {
        if !self.placed {
            self.placed = true;
            self.window.center(ctx.state.screen.size());
            ctx.state.ui.activate(self.window.id());
        }
    }

    pub fn press(&mut self, ui: &Frame, x: i32, y: i32) -> bool {
        let inside = self.window.accepts(ui, x, y);
        if inside && self.window.drag_handle(x, y) {
            self.grab = Some((x - self.window.origin.0, y - self.window.origin.1));
        }
        inside
    }

    pub fn release(&mut self) {
        self.grab = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) -> bool {
        let moved = self.grab.map(|(dx, dy)| (x - dx, y - dy)).filter(|&to| to != self.window.origin);
        if let Some(to) = moved {
            self.window.origin = to;
        }
        self.window.hover(x, y, false);
        moved.is_some()
    }

    pub fn handle(&mut self, ui: &Frame, event: &Event) -> Option<Vec<String>> {
        match *event {
            Event::Press { x, y } => {
                self.press(ui, x as i32, y as i32);
                None
            }
            Event::Release { .. } => {
                self.release();
                None
            }
            Event::Hover { x, y } => {
                self.hover(x as i32, y as i32);
                None
            }
            Event::Click { x, y } => super::panel::clicked(&self.window, ui, x as i32, y as i32),
            _ => None,
        }
    }

    pub fn clicked(&self, ui: &Frame, x: i32, y: i32) -> Option<Vec<String>> {
        self.window.accepts(ui, x, y).then(|| self.window.hit(x, y).unwrap_or_default())
    }
}

pub fn named(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caret {
    Shown,
    Hidden,
}

impl Caret {
    pub fn of(focus: Option<&Focus>) -> Self {
        if focus.is_some() { Self::Shown } else { Self::Hidden }
    }

    fn value(self) -> &'static str {
        match self {
            Self::Shown => "true",
            Self::Hidden => "false",
        }
    }
}

pub fn show_input(window: &mut Window, name: &str, text: &str, caret: Caret) {
    let Some(input) = window.node_mut(name) else { return };
    if input.caption != text {
        text.clone_into(&mut input.caption);
    }
    let caret = caret.value();
    if input.var(CARET) != Some(caret) {
        input.vars.insert(CARET.into(), caret.into());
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
    fn a_grabbed_dialog_follows_the_pointer_until_it_is_released() {
        let mut dialog = Dialog::new(Window::new(Node::default()));
        dialog.grab = Some((4, 6));
        assert!(dialog.hover(14, 26));
        assert_eq!(dialog.window.origin, (10, 20));
        assert!(!dialog.hover(14, 26));
        dialog.release();
        assert!(!dialog.hover(90, 90));
        assert_eq!(dialog.window.origin, (10, 20));
    }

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
