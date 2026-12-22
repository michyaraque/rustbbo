use ui::layout::Node;
use ui::skin::Rect;

use super::config::GRID_SLOTS;
use super::grid::{GridInput, GridPlacement, Size};
use super::kit::{Kit, colorize};
use super::movers::Movers;
use super::widget::Widget;

pub const CONTENT: &str = "content_background";
pub const MOVING_OBJECTS: &str = "moving_objects_container";
const GRID_PLACEHOLDER: &str = "placeholder_dynamic_widget_slots";
const SEPARATOR_TITLE: &str = "separator_title";
const SLOT_ROOTS: [&str; 2] = ["widget_slot_4_root", "widget_slot_5_root"];

pub struct Parts<'a> {
    pub background: &'a Node,
    pub fixed: &'a [(String, Widget)],
    pub slots: &'a [Option<Widget>; GRID_SLOTS],
    pub separators: &'a [Option<Node>; 2],
    pub movers: &'a Movers,
}

pub fn separator(kit: &mut Kit, title: &str) -> Node {
    let mut node = kit.layouts().separator.root.clone();
    let caption = kit.localize(title);
    if let Some(label) = node.find_mut(SEPARATOR_TITLE) {
        label.caption = caption;
        colorize(label, &kit.config.common);
    }
    kit.autosize(node)
}

pub fn grid_input(kit: &Kit, slots: &[Option<Widget>; GRID_SLOTS], separators: &[Option<Node>; 2]) -> GridInput {
    GridInput {
        slots: std::array::from_fn(|i| slots[i].as_ref().and_then(|w| w.node(kit)).map(|n| Size { w: n.rect.w, h: n.rect.h })),
        separators: std::array::from_fn(|i| separators[i].as_ref().map_or(0, |n| n.rect.h)),
    }
}

fn place(grid: &mut Node, name: &str, rect: Rect) {
    if let Some(node) = grid.find_mut(name) {
        node.rect = rect;
    }
}

fn hold(slot: &mut Node, widget: Node) {
    slot.rect.w = slot.rect.w.max(widget.rect.x + widget.rect.w);
    slot.children.push(widget);
}

fn grid(kit: &Kit, parts: &Parts, p: &GridPlacement) -> Node {
    let mut grid = kit.layouts().grid.root.clone();
    grid.rect = p.root;
    for (name, rect) in [
        ("widgetlist_fromtop", p.list),
        ("center_slots_container", p.center_container),
        ("widget_slots_center_scrollable", p.center),
        ("widget_slots_center_left", p.left),
        ("widget_slots_right", p.right_container),
        ("widget_slots_center_right", p.right),
        (SLOT_ROOTS[0], p.slot_roots[0]),
        (SLOT_ROOTS[1], p.slot_roots[1]),
    ] {
        place(&mut grid, name, rect);
    }
    for (i, (root, separator)) in SLOT_ROOTS.iter().zip(parts.separators).enumerate() {
        if let (Some(node), Some(separator)) = (grid.find_mut(root), separator) {
            let mut separator = separator.clone();
            separator.rect = Rect::new(0, 0, separator.rect.w, p.separators[i].h);
            node.children.insert(0, separator);
        }
    }
    for (i, widget) in parts.slots.iter().enumerate() {
        let Some(slot) = grid.find_mut(&format!("widget_slot_{}", i + 1)) else { continue };
        slot.rect = p.slots[i];
        if let Some(mut node) = widget.as_ref().and_then(|w| w.node(kit)) {
            if i > 0 {
                node.rect.y = 0;
            }
            hold(slot, node);
        }
    }
    grid
}

pub fn has_grid(root: &Node) -> bool {
    root.find(GRID_PLACEHOLDER).is_some()
}

pub fn centred_origin(root: &Node, screen: (i32, i32)) -> (i32, i32) {
    if has_grid(root) { (0, 0) } else { (((screen.0 - root.rect.w) / 2).max(0), ((screen.1 - root.rect.h) / 2).max(0)) }
}

pub fn compose(kit: &Kit, parts: &Parts, placement: &GridPlacement, screen: (i32, i32)) -> Node {
    let mut root = parts.background.clone();
    let origin = centred_origin(&root, screen);
    let scales = has_grid(&root);
    if let Some(content) = root.find_mut(CONTENT) {
        for (placeholder, widget) in parts.fixed {
            let Some(index) = content.children.iter().position(|c| &*c.name == placeholder.as_str()) else { continue };
            if let Some(mut node) = widget.node(kit) {
                let at = content.children[index].rect;
                (node.rect.x, node.rect.y) = (at.x, at.y);
                content.children[index] = node;
            }
        }
        if let Some(movers) = content.find_mut(MOVING_OBJECTS) {
            movers.children.extend(parts.movers.nodes(&kit.layouts().moving_object.root));
        }
        if let Some(index) = content.children.iter().position(|c| &*c.name == GRID_PLACEHOLDER) {
            content.children[index] = grid(kit, parts, placement);
        }
    }
    if scales {
        root.resize(screen.0, screen.1);
    } else {
        (root.rect.x, root.rect.y) = origin;
    }
    root
}

pub fn patch(root: &mut Node, node: &Node) -> bool {
    let Some(shown) = root.find_mut(&node.name) else { return false };
    if (shown.rect.w, shown.rect.h, shown.visible) != (node.rect.w, node.rect.h, node.visible) {
        return false;
    }
    let (x, y) = (shown.rect.x, shown.rect.y);
    shown.clone_from(node);
    (shown.rect.x, shown.rect.y) = (x, y);
    true
}

pub fn movers_path(root: &Node) -> Option<(usize, usize)> {
    let content = root.children.iter().position(|c| &*c.name == CONTENT)?;
    let movers = root.children[content].children.iter().position(|c| &*c.name == MOVING_OBJECTS)?;
    Some((content, movers))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, rect: Rect) -> Node {
        Node { name: name.into(), rect, ..Node::default() }
    }

    #[test]
    fn a_redrawn_widget_is_swapped_in_place_unless_its_size_changes() {
        let mut root = Node { children: vec![node("widget", Rect::new(30, 40, 100, 50))], ..Node::default() };
        let redrawn = Node { caption: "new".into(), ..node("widget", Rect::new(0, 0, 100, 50)) };
        assert!(patch(&mut root, &redrawn));
        assert_eq!((root.children[0].caption.as_str(), root.children[0].rect), ("new", Rect::new(30, 40, 100, 50)));
        assert!(!patch(&mut root, &node("widget", Rect::new(0, 0, 100, 51))));
        assert!(!patch(&mut root, &Node { visible: false, ..redrawn }));
        assert!(!patch(&mut root, &node("other", Rect::default())));
    }

    #[test]
    fn a_slot_reaches_the_end_of_an_indented_widget() {
        let mut slot = node("slot", Rect::new(0, 0, 577, 57));
        hold(&mut slot, node("widget", Rect::new(186, 0, 577, 57)));
        assert_eq!(slot.rect, Rect::new(0, 0, 763, 57));
        hold(&mut slot, node("narrow", Rect::new(0, 0, 100, 57)));
        assert_eq!(slot.rect.w, 763);
    }

    #[test]
    fn a_layout_without_a_grid_is_centred() {
        let mut root = node("reception", Rect::new(0, 0, 1172, 822));
        assert_eq!(centred_origin(&root, (1372, 700)), (100, 0));
        root.children.push(node(GRID_PLACEHOLDER, Rect::default()));
        assert_eq!(centred_origin(&root, (1372, 900)), (0, 0));
    }
}
