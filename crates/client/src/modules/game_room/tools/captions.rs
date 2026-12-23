use ui::layout::Node;
use ui::window::Window;

use super::title;

const PANEL: &str = "window_bg";
const ROWS: &str = "itemlist_buttons";
const HISTORY: &str = "cnt_history";
const ZOOM_IN: &str = "zoom_in_btn";
const ZOOM_BUTTONS: [&str; 2] = [ZOOM_IN, "zoom_out_btn"];
const TEXT: &str = "text";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Widening(i32);

impl Widening {
    pub fn fit(&mut self, window: &mut Window, mut fitting: impl FnMut(&Node) -> i32) {
        let Some(rows) = window.root.find(ROWS) else { return };
        let missing = rows.children.iter().filter(|row| row.visible && &*row.name != title::ROW).filter_map(|row| missing_width(row, &mut fitting)).max().unwrap_or(0);
        let widening = (self.0 + missing).max(0);
        let change = widening - self.0;
        if change == 0 {
            return;
        }
        self.0 = widening;
        window.root.rect.w += change;
        for name in [PANEL, ROWS] {
            if let Some(node) = window.node_mut(name) {
                node.rect.w += change;
            }
        }
        if let Some(rows) = window.node_mut(ROWS) {
            rows.children.iter_mut().filter(|row| &*row.name != HISTORY).for_each(|row| widen(row, change));
        }
        window.arrange();
    }
}

fn missing_width(row: &Node, fitting: &mut impl FnMut(&Node) -> i32) -> Option<i32> {
    let text = row.children.iter().find(|child| &*child.kind == TEXT)?;
    let end = row.children.iter().find(|child| &*child.name == ZOOM_IN).map_or(text.rect.x + text.rect.w, |button| button.rect.x);
    Some(text.rect.x + fitting(text) - end)
}

fn widen(row: &mut Node, change: i32) {
    row.rect.w += change;
    for child in &mut row.children {
        if ZOOM_BUTTONS.contains(&&*child.name) {
            child.rect.x += change;
        } else if &*child.kind == TEXT {
            child.rect.w += change;
            child.width_limits.1 += change;
        } else if child.background {
            child.rect.w += change;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn node(kind: &str, name: &str, rect: Rect, children: Vec<Node>) -> Node {
        Node { kind: kind.into(), name: name.into(), rect, children, ..Node::default() }
    }

    fn toolbar() -> Window {
        let zoom = vec![
            node(TEXT, "zoom_text", Rect::new(6, 4, 90, 14), vec![]),
            node("region", ZOOM_IN, Rect::new(87, 3, 18, 19), vec![]),
            node("region", "zoom_out_btn", Rect::new(107, 3, 18, 19), vec![]),
        ];
        let share = vec![node(TEXT, "text_share", Rect::new(36, 3, 90, 14), vec![])];
        let rows = vec![
            node("container", "", Rect::new(0, 0, 130, 30), zoom),
            node("region", "button_share", Rect::new(0, 30, 130, 25), share),
            node("container", HISTORY, Rect::new(3, 55, 115, 43), vec![]),
        ];
        let rows = node("container", ROWS, Rect::new(24, 6, 140, 223), rows);
        let panel = node("container", PANEL, Rect::new(1, 0, 164, 229), vec![rows]);
        Window::new(node("container", "", Rect::new(-2, 0, 165, 229), vec![panel]))
    }

    fn placed(window: &Window) -> [i32; 5] {
        let rect = |name: &str| window.root.find(name).unwrap().rect;
        [rect(PANEL).w, rect(ZOOM_IN).x, rect("zoom_out_btn").x, rect("text_share").w, rect(HISTORY).w]
    }

    #[test]
    fn captions_that_fit_leave_the_toolbar_as_it_is() {
        let mut window = toolbar();
        Widening::default().fit(&mut window, |_| 70);
        assert_eq!(placed(&window), [164, 87, 107, 90, 115]);
    }

    #[test]
    fn the_longest_caption_widens_the_toolbar_until_a_shorter_one_replaces_it() {
        let (mut window, mut widening) = (toolbar(), Widening::default());
        let zoom_width = |width: i32| move |text: &Node| if &*text.name == "zoom_text" { width } else { 70 };
        for _ in 0..2 {
            widening.fit(&mut window, zoom_width(101));
            assert_eq!(placed(&window), [184, 107, 127, 110, 115]);
        }
        widening.fit(&mut window, zoom_width(60));
        assert_eq!(placed(&window), [164, 87, 107, 90, 115]);
        widening.fit(&mut window, |text| if &*text.name == "text_share" { 120 } else { 60 });
        assert_eq!(placed(&window), [194, 117, 137, 120, 115]);
    }
}
