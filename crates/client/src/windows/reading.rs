use std::borrow::Cow;

use ui::layout::Node;
use ui::scrollbar;
use ui::target;
use ui::window::{Window, WindowId};

use crate::host::Focus;

const FIELD: &str = "reading";
const CARET: &str = "caret";

#[derive(Debug, Default)]
pub struct Reading {
    spot: Option<(WindowId, Vec<usize>)>,
}

fn is_readable(node: &Node) -> bool {
    match &*node.kind {
        "input" => node.var("editable") == Some("false") && node.var("selectable") != Some("false"),
        "html" => node.var("selectable") == Some("true"),
        _ => false,
    }
}

fn text(node: &Node) -> Cow<'_, str> {
    if &*node.kind == "html" { ui::paint::plain_html(&node.caption) } else { node.caption.as_str().into() }
}

fn at_path_mut<'a>(root: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    path.iter().try_fold(root, |node, &index| node.children.get_mut(index))
}

impl Reading {
    pub fn press(&mut self, owner: &'static str, window: &Window, (x, y): (i32, i32), focus: &mut Option<Focus>) {
        let Some(path) = target::under(&window.root, window.origin, (x, y)) else { return };
        let node = scrollbar::at_path(&window.root, &path);
        if !is_readable(node) {
            return;
        }
        let spot = Some((window.id(), path));
        if self.spot == spot && focus.as_ref().is_some_and(|focus| focus.is(owner, FIELD)) {
            return;
        }
        *focus = Some(Focus::reading(owner, FIELD, text(node)));
        self.spot = spot;
    }

    pub fn sync(&mut self, owner: &str, window: &mut Window, focus: Option<&Focus>) {
        let Some((_, path)) = self.spot.as_ref().filter(|(id, _)| *id == window.id()) else { return };
        let node = at_path_mut(&mut window.root, path).filter(|node| is_readable(node));
        let focus = focus.filter(|focus| focus.is(owner, FIELD));
        let reads = node.is_some_and(|node| {
            let reads = focus.is_some_and(|focus| focus.text == text(node));
            let caret = if reads { "true" } else { "false" };
            if node.var(CARET) != Some(caret) {
                node.vars.insert(CARET.into(), caret.into());
            }
            reads
        });
        if !reads {
            self.spot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::param::INPUT_PROCESSOR;
    use ui::skin::Rect;

    use super::*;

    fn field(y: i32, editable: &str, caption: &str) -> Node {
        let vars = [("editable".into(), editable.into())].into_iter().collect();
        Node {
            kind: "input".into(),
            rect: Rect::new(0, y, 50, 10),
            params: INPUT_PROCESSOR,
            caption: caption.into(),
            vars,
            ..Node::default()
        }
    }

    #[test]
    fn a_selectable_html_is_read_without_its_marks() {
        let mut html = field(0, "false", "Use <font color=\"#ffffaa\">$(name)</font>");
        html.kind = "html".into();
        let mut window = Window::new(Node { rect: Rect::new(0, 0, 50, 10), children: vec![html], ..Node::default() });
        let (mut reading, mut focus) = (Reading::default(), None);
        reading.press("module", &window, (5, 5), &mut focus);
        assert_eq!(focus, None);
        window.root.children[0].vars.insert("selectable".into(), "true".into());
        reading.press("module", &window, (5, 5), &mut focus);
        assert_eq!(focus.as_ref().map(|focus| focus.text.as_str()), Some("Use $(name)"));
        reading.sync("module", &mut window, focus.as_ref());
        assert_eq!(window.root.children[0].var(CARET), Some("true"));
    }

    #[test]
    fn a_press_reads_the_text_under_it_until_the_focus_moves_on() {
        let children = vec![field(0, "false", "first"), field(10, "true", "typed"), field(20, "false", "last")];
        let mut window = Window::new(Node { rect: Rect::new(0, 0, 50, 30), children, ..Node::default() });
        let (mut reading, mut focus) = (Reading::default(), None);
        reading.press("module", &window, (5, 15), &mut focus);
        assert_eq!(focus, None);
        reading.press("module", &window, (5, 25), &mut focus);
        assert_eq!(focus.as_ref().map(|focus| focus.text.as_str()), Some("last"));
        reading.sync("module", &mut window, focus.as_ref());
        assert_eq!(window.root.children[2].var(CARET), Some("true"));
        reading.press("module", &window, (5, 5), &mut focus);
        assert_eq!(focus.as_ref().map(|focus| focus.text.as_str()), Some("first"));
        reading.sync("module", &mut window, None);
        assert_eq!((window.root.children[0].var(CARET), reading.spot), (Some("false"), None));
    }
}
