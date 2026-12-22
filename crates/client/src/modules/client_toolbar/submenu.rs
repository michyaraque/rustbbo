use ui::layout::Node;
use ui::window::Window;

use crate::widgets::counter;
use crate::host::Ctx;
use crate::windows;

const LEFT: i32 = 3;
const TOOLBAR_HEIGHT: i32 = 46;
const COUNTER_MARGIN: i32 = 5;
const FIELD_TEXT: &str = "field_text";
const HOVER_TEXT: &str = "0x21cff4";
const TEXT: &str = "0xffffff";

pub fn highlight(window: &mut Window, item: &str, on: bool) {
    window.show(&format!("{item}_icon_color"), on);
    window.show(&format!("{item}_icon_grey"), !on);
    if let Some(text) = window.node_mut(item).and_then(|n| n.find_mut(FIELD_TEXT)) {
        text.vars.insert("text_color".into(), if on { HOVER_TEXT } else { TEXT }.into());
    }
}

pub fn count(ctx: &mut Ctx, window: &mut Window, counts: &[(&str, i32)]) {
    let Some(boot) = ctx.state.boot.clone() else { return };
    let ui = &boot.content.ui;
    let template: &Node = &ui.unseen_counter.root;
    for &(item, count) in counts {
        if let Some(node) = window.node_mut(item) {
            counter::set(node, count, template, COUNTER_MARGIN);
        }
    }
    widen_items(&mut window.root, &mut |text| windows::fitting_width(ui, &mut ctx.state.text, text));
    windows::autosize(window, ui, &mut ctx.state.text);
}

fn widen_items(node: &mut Node, fitting: &mut impl FnMut(&Node) -> i32) {
    let Some(at) = node.children.iter().position(|child| &*child.name == FIELD_TEXT) else {
        return node.children.iter_mut().for_each(|child| widen_items(child, fitting));
    };
    let text = &mut node.children[at];
    let width = fitting(text);
    let missing = width - node.rect.w;
    if missing <= 0 {
        return;
    }
    text.width_limits.1 = width;
    node.rect.w = width;
    for child in &mut node.children {
        child.rect.x += missing / 2;
    }
    let text = &mut node.children[at];
    (text.rect.x, text.rect.w) = (0, width);
}

pub fn place(window: &mut Window, screen_height: i32) {
    let b = window.root.rect;
    window.origin = (LEFT - b.x, screen_height - TOOLBAR_HEIGHT - b.h - b.y);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn menu() -> Node {
        let node = |name: &str, rect: Rect, children: Vec<Node>| Node { name: name.into(), rect, children, ..Node::default() };
        let text = Node { width_limits: (0, 60), ..node(FIELD_TEXT, Rect::new(8, 32, 44, 14), vec![]) };
        let item = node("quests", Rect::new(12, 2, 60, 48), vec![node("quests_icon_grey", Rect::new(14, 0, 32, 30), vec![]), text]);
        node("menu_items", Rect::new(3, 3, 359, 50), vec![item])
    }

    fn placed(menu: &Node) -> (i32, i32, i32, i32) {
        let rect = |name: &str| menu.find(name).unwrap().rect;
        (rect("quests").w, rect("quests_icon_grey").x, rect(FIELD_TEXT).x, rect(FIELD_TEXT).w)
    }

    #[test]
    fn items_grow_with_captions_wider_than_them_and_keep_their_icon_centered() {
        let mut menu = menu();
        widen_items(&mut menu, &mut |_| 60);
        assert_eq!(placed(&menu), (60, 14, 8, 44));
        for _ in 0..2 {
            widen_items(&mut menu, &mut |_| 84);
            assert_eq!(placed(&menu), (84, 26, 0, 84));
        }
    }
}
