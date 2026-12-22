use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use super::super::form::ControlId;
use super::super::hit::Hit;

pub fn arrange_subtree(node: &mut Node) {
    let mut window = ui::window::Window::new(std::mem::take(node));
    window.arrange();
    *node = window.root.into_node();
}

pub(in crate::modules::game_wired) fn container(w: i32, h: i32, children: Vec<Node>) -> Node {
    Node { rect: Rect::new(0, 0, w, h), children, ..Node::default() }
}

fn fade(node: &mut Node, blend: f32) {
    node.blend *= blend;
    if node.params & PARENT_CONTEXT != 0 {
        node.children.iter_mut().for_each(|c| fade(c, blend));
    }
}

pub(super) fn share_context(node: &mut Node) {
    if &*node.kind == "container" && node.params & PARENT_CONTEXT == 0 {
        node.params |= PARENT_CONTEXT;
        let blend = std::mem::replace(&mut node.blend, 1.0);
        node.children.iter_mut().for_each(|c| fade(c, blend));
    }
    node.children.iter_mut().for_each(share_context);
}

pub(in crate::modules::game_wired) fn at(mut node: Node, x: i32, y: i32) -> Node {
    node.rect.x = x;
    node.rect.y = y;
    node
}

pub(in crate::modules::game_wired) fn stack(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut y = 0;
    let mut bottom = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.y = y;
        bottom = y + n.rect.h;
        y = bottom + spacing;
    }
    bottom
}

pub(in crate::modules::game_wired) fn row(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut x = 0;
    let mut right = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.x = x;
        right = x + n.rect.w;
        x = right + spacing;
    }
    right
}

pub(super) fn margins(frame: &Node) -> [i32; 4] {
    let m = |k: &str| frame.var(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    [m("margin_left"), m("margin_top"), m("margin_right"), m("margin_bottom")]
}

pub fn name_parts(name: &str) -> (String, String) {
    let mut parts = name.splitn(3, ':');
    let first = parts.next().unwrap_or_default().to_uppercase();
    let second = parts.next().unwrap_or_default().trim_start_matches(' ').to_string();
    (first, second)
}

pub fn slider_reference(window: &Node, id: ControlId) -> Option<(Rect, i32)> {
    fn walk(node: &Node, origin: (i32, i32), knob: &str) -> Option<(Rect, i32)> {
        let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
        if &*node.name == "slider_movement_area"
            && node.visible
            && let Some(k) = node.children.iter().find(|c| &*c.name == knob)
        {
            return Some((r, r.w - k.rect.w));
        }
        node.children.iter().find_map(|c| walk(c, (r.x, r.y), knob))
    }
    walk(window, (0, 0), &Hit::Knob(id).name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_on_the_first_colon_only() {
        assert_eq!(name_parts("Wired Trigger: Avatar says"), ("WIRED TRIGGER".into(), "Avatar says".into()));
        assert_eq!(name_parts("a:b:c"), ("A".into(), "b".into()));
        assert_eq!(name_parts("Plain"), ("PLAIN".into(), String::new()));
    }

    #[test]
    fn sharing_the_context_hands_the_blend_down_once() {
        let field = Node {
            kind: "border".into(),
            params: PARENT_CONTEXT,
            children: vec![Node { kind: "text".into(), ..Node::default() }],
            ..Node::default()
        };
        let mut row = container(5, 5, vec![container(5, 5, vec![field])]);
        crate::windows::disable_choices(&mut row.children[0], true);
        crate::windows::disable_choices(&mut row, true);
        share_context(&mut row);
        let inner = &row.children[0];
        assert_eq!((row.blend, inner.blend), (1.0, 1.0));
        assert_eq!((inner.children[0].blend, inner.children[0].children[0].blend), (0.5, 0.5));
    }

    #[test]
    fn stacks_skip_hidden_items() {
        let mut nodes = vec![container(5, 10, vec![]), Node { visible: false, ..container(5, 10, vec![]) }, container(5, 7, vec![])];
        assert_eq!(stack(&mut nodes, 5), 22);
        assert_eq!(nodes[2].rect.y, 15);
    }
}
