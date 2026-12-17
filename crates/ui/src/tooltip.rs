use crate::desktop::WindowId;
use crate::expand::{Templates, expand};
use crate::layout::{Node, TOOL_TIP_CAPTION};
use crate::param::{BOUND_TO_PARENT, EXPAND_TO_CHILDREN};
use crate::skin::Descriptions;
use crate::target;
use crate::window::Window;

pub const OFFSET: (i32, i32) = (20, 20);
const DEFAULT_DELAY_MS: u32 = 500;
const DELAY: &str = "tool_tip_delay";
const KIND: &str = "tooltip";
const NAME: &str = "ToolTip";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub owner: WindowId,
    pub caption: String,
    pub style: i32,
    path: Vec<usize>,
    delay_ms: u32,
}

impl Hint {
    pub fn of(owner: WindowId, path: Vec<usize>, node: &Node) -> Option<Self> {
        if !target::shows_tool_tips(node) {
            return None;
        }
        let caption = node.var(TOOL_TIP_CAPTION).filter(|c| !c.is_empty())?.to_string();
        let delay_ms = node.var(DELAY).and_then(|d| d.parse().ok()).unwrap_or(DEFAULT_DELAY_MS);
        Some(Self { owner, caption, style: node.style, path, delay_ms })
    }

    fn matches(&self, owner: WindowId, path: &[usize], node: &Node) -> bool {
        self.owner == owner
            && self.path == path
            && self.style == node.style
            && target::shows_tool_tips(node)
            && node.var(TOOL_TIP_CAPTION).is_some_and(|c| c == self.caption)
            && node.var(DELAY).and_then(|d| d.parse().ok()).unwrap_or(DEFAULT_DELAY_MS) == self.delay_ms
    }

    pub fn node(&self, descriptions: &Descriptions, templates: &Templates) -> Node {
        let mut node = Node {
            kind: KIND.into(),
            name: NAME.into(),
            style: self.style,
            caption: self.caption.clone(),
            params: BOUND_TO_PARENT | EXPAND_TO_CHILDREN,
            rect: templates.layout_size(descriptions, KIND, self.style).unwrap_or_default(),
            ..Node::default()
        };
        expand(&mut node, descriptions, templates);
        node
    }
}

#[derive(Debug, Clone, Default)]
pub struct ToolTips {
    seen: Option<Hint>,
    hovered: Option<Hint>,
    kept: bool,
    since: f64,
    pub window: Option<Window>,
}

impl ToolTips {
    pub fn see(&mut self, hint: Hint) {
        self.seen = Some(hint);
        self.kept = false;
    }

    pub fn keep(&mut self, owner: WindowId, path: &[usize], node: &Node) -> bool {
        let kept = self.hovered.as_ref().is_some_and(|h| h.matches(owner, path, node));
        if kept {
            self.seen = None;
            self.kept = true;
        }
        kept
    }

    pub fn settle(&mut self, time: f64) {
        let seen = self.seen.take();
        if std::mem::take(&mut self.kept) {
            return;
        }
        if seen != self.hovered {
            self.hovered = seen;
            self.since = time;
            self.window = None;
        }
    }

    pub fn shown(&self, owner: WindowId, time: f64) -> Option<&Hint> {
        self.hovered.as_ref().filter(|h| h.owner == owner && (time - self.since) * 1000.0 >= h.delay_ms as f64)
    }
}

pub fn place(window: &mut Window, mouse: (i32, i32), desktop: (i32, i32)) {
    let (w, h) = (window.root.rect.w, window.root.rect.h);
    let x = (mouse.0 + OFFSET.0).max(0);
    let y = (mouse.1 + OFFSET.1).max(0);
    let x = x - (x + w - desktop.0).max(0);
    let y = y - (y + h - desktop.1).max(0);
    window.origin = (x - window.root.rect.x, y - window.root.rect.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(caption: Option<&str>) -> Node {
        let mut node = Node { kind: "button".into(), style: 3, ..Node::default() };
        if let Some(c) = caption {
            node.vars.insert(TOOL_TIP_CAPTION.into(), c.into());
        }
        node
    }

    #[test]
    fn a_hovered_element_with_a_caption_shows_its_tip_after_the_delay() {
        let id = WindowId::next();
        assert!(Hint::of(id, vec![], &button(None)).is_none());
        assert!(Hint::of(id, vec![], &Node { kind: "text".into(), ..button(Some("tip")) }).is_none());
        let hint = Hint::of(id, vec![0], &button(Some("Visit"))).unwrap();
        let node = hint.node(&Descriptions::default(), &Templates::default());
        assert_eq!((node.caption.as_str(), node.style, &*node.kind), ("Visit", 3, "tooltip"));
        let mut tips = ToolTips::default();
        tips.see(hint.clone());
        tips.settle(1.0);
        assert!(tips.shown(id, 1.4).is_none());
        tips.see(hint.clone());
        tips.settle(1.5);
        assert!(tips.shown(id, 1.5).is_some());
        assert!(tips.shown(WindowId::next(), 1.5).is_none());
        tips.settle(1.6);
        assert!(tips.shown(id, 2.0).is_none());
    }

    #[test]
    fn keeping_the_same_element_holds_the_tip_without_a_new_hint() {
        let id = WindowId::next();
        let node = button(Some("Visit"));
        let mut tips = ToolTips::default();
        assert!(!tips.keep(id, &[0], &node));
        tips.see(Hint::of(id, vec![0], &node).unwrap());
        tips.settle(1.0);
        assert!(tips.keep(id, &[0], &node));
        tips.settle(1.6);
        assert!(tips.shown(id, 1.6).is_some());
        assert!(!tips.keep(id, &[1], &node));
        assert!(!tips.keep(id, &[0], &button(Some("Other"))));
        tips.see(Hint::of(id, vec![1], &node).unwrap());
        assert!(tips.keep(id, &[0], &node));
        tips.settle(1.7);
        assert!(tips.shown(id, 1.7).is_some());
        tips.see(Hint::of(id, vec![1], &node).unwrap());
        tips.settle(1.8);
        assert!(tips.shown(id, 1.8).is_none());
    }

    #[test]
    fn the_tip_follows_the_pointer_inside_the_desktop() {
        let mut w = Window::new(Node { rect: crate::skin::Rect::new(0, 0, 60, 22), ..Node::default() });
        place(&mut w, (100, 100), (800, 600));
        assert_eq!(w.origin, (120, 120));
        place(&mut w, (780, 590), (800, 600));
        assert_eq!(w.origin, (740, 578));
    }
}
