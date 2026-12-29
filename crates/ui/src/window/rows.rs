use super::Window;
use crate::arrange::viewport;
use crate::desktop::Frame;
use crate::layout::Node;
use crate::scrollbar::Range;

pub const DRAGS_ROWS: &str = "drags_rows";
const STARTS_AFTER: i32 = 6;
const WRITTEN: [&str; 2] = ["input", "password"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowsDrag {
    target: Vec<usize>,
    last: i32,
    moved: i32,
}

fn rows_under(root: &Node, pressed: &[usize]) -> Option<Vec<usize>> {
    let (mut node, mut drags, mut found) = (root, root.var(DRAGS_ROWS) == Some("true"), None);
    for (depth, &i) in pressed.iter().enumerate() {
        node = node.children.get(i)?;
        drags |= node.var(DRAGS_ROWS) == Some("true");
        if drags && viewport(node) && node.extent > node.rect.h {
            found = Some(pressed[..=depth].to_vec());
        }
    }
    found.filter(|_| !WRITTEN.contains(&&*node.kind))
}

fn node_at_mut<'a>(root: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    path.iter().try_fold(root, |node, &i| node.children.get_mut(i))
}

impl Window {
    pub(super) fn press_rows(&mut self, pressed: &[usize], y: i32) {
        let is_free = self.lift.is_none() && self.moving.is_none() && self.scale.is_none();
        self.rows = rows_under(&self.root, pressed).filter(|_| is_free).map(|target| RowsDrag { target, last: y, moved: 0 });
    }

    pub(super) fn drag_rows(&mut self, frame: &mut Frame, y: i32) {
        let Some(mut drag) = self.rows.take().filter(|_| frame.down) else { return };
        let by = drag.last - y;
        drag.last = y;
        drag.moved += by.abs();
        if drag.moved < STARTS_AFTER {
            self.rows = Some(drag);
            return;
        }
        frame.cancel_click();
        let Some(node) = node_at_mut(&mut self.root, &drag.target).filter(|node| viewport(node)) else { return };
        let scroll = Range::of(node).by(by);
        if scroll != node.scroll {
            node.scroll = scroll;
            self.arrange();
        }
        self.rows = Some(drag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;

    fn list(drags: bool) -> Window {
        let var = if drags { r#"<variables><var key="drags_rows" value="true" type="Boolean"/></variables>"# } else { "" };
        let rows: String =
            (0..10).map(|n| format!(r#"<region x="0" y="0" width="50" height="20" params="1" style="0" name="row{n}"/>"#)).collect();
        let xml = format!(
            r#"<layout><window><container x="0" y="0" width="60" height="60" params="0" style="0" name="rows">{var}<children>
            <itemlist_vertical x="0" y="0" width="50" height="60" params="0" style="0" name="list" tags="_ITEMLIST"><children>{rows}</children></itemlist_vertical>
            </children></container></window></layout>"#
        );
        let mut window = Window::new(Layout::parse(&xml, |_| None).unwrap().root);
        window.arrange();
        window
    }

    fn drag(window: &mut Window, frame: &mut Frame, from: (i32, i32), to: &[i32]) -> i32 {
        (frame.down, frame.pressed, frame.mouse) = (true, Some(from), from);
        frame.press(from.0, from.1);
        window.pointer(frame);
        frame.pressed = None;
        for &y in to {
            frame.mouse = (from.0, y);
            window.pointer(frame);
        }
        frame.down = false;
        window.pointer(frame);
        window.root.find("list").map_or(-1, |list| list.scroll)
    }

    #[test]
    fn a_list_that_lets_its_rows_be_dragged_follows_the_pointer_and_the_press_is_no_click() {
        let mut frame = Frame::default();
        let mut window = list(true);
        assert_eq!(drag(&mut window, &mut frame, (20, 50), &[47]), 0, "a shaking hand is still a click");
        assert!(frame.completes_click(20, 47));
        assert_eq!(drag(&mut window, &mut frame, (20, 50), &[40, 20]), 30, "the rows go up with the pointer");
        assert!(!frame.completes_click(20, 20), "a drag is not a click");
        assert_eq!(drag(&mut window, &mut frame, (20, 20), &[30, 50]), 0, "and down, as far as the first row");
        assert_eq!(drag(&mut list(false), &mut frame, (20, 50), &[40, 20]), 0, "other lists scroll only with the wheel and the bar");
    }
}
