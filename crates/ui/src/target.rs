use crate::layout::Node;
use crate::param::{DRAG_TARGET, DRAG_TRIGGER, INPUT_PROCESSOR, ROUTE_TO_PARENT};
use crate::scrollbar;
use crate::skin::{Rect, State};

const PROCESSORS: [&str; 37] = [
    "button",
    "button_thick",
    "button_group_left",
    "button_group_center",
    "button_group_right",
    "bubble",
    "checkbox",
    "closebutton",
    "container_button",
    "dropmenu",
    "dropmenu_item",
    "droplist",
    "droplist_item",
    "frame",
    "header",
    "html",
    "iconbutton",
    "input",
    "link",
    "password",
    "radiobutton",
    "region",
    "scaler",
    "scrollbar_horizontal",
    "scrollbar_vertical",
    "scrollbar_slider_button_up",
    "scrollbar_slider_button_down",
    "scrollbar_slider_button_left",
    "scrollbar_slider_button_right",
    "scrollbar_slider_bar_horizontal",
    "scrollbar_slider_bar_vertical",
    "selector",
    "selector_list",
    "tab_button",
    "tab_container_button",
    "tab_selector",
    "tooltip",
];

const PLAIN: [&str; 6] = ["bubble", "frame", "header", "html", "input", "password"];

pub fn shows_tool_tips(node: &Node) -> bool {
    PROCESSORS.contains(&&*node.kind) && !PLAIN.contains(&&*node.kind)
}

pub fn shows_hand(node: &Node) -> bool {
    shows_tool_tips(node)
}

pub fn processes_input(node: &Node) -> bool {
    node.params & INPUT_PROCESSOR != 0 || PROCESSORS.contains(&&*node.kind)
}

fn accepted(root: &Node, path: &[usize]) -> Option<usize> {
    let mut depth = path.len();
    loop {
        let node = scrollbar::at_path(root, &path[..depth]);
        if node.state == State::Disabled {
            return None;
        }
        match depth {
            0 => return Some(0),
            _ if node.params & ROUTE_TO_PARENT == ROUTE_TO_PARENT => depth -= 1,
            _ => return Some(depth),
        }
    }
}

fn visit(root: &Node, node: &Node, origin: (i32, i32), point: (i32, i32), path: &mut Vec<usize>) -> bool {
    if !node.visible {
        return false;
    }
    let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let inside = r.contains(point.0, point.1);
    if inside || !node.clipping {
        for (i, child) in node.children.iter().enumerate().rev() {
            path.push(i);
            if visit(root, child, (r.x, r.y), point, path) {
                return true;
            }
            path.pop();
        }
    }
    if !inside || !processes_input(node) {
        return false;
    }
    let Some(depth) = accepted(root, path) else { return false };
    path.truncate(depth);
    true
}

pub fn under_into(root: &Node, origin: (i32, i32), point: (i32, i32), path: &mut Vec<usize>) -> bool {
    path.clear();
    visit(root, root, origin, point, path)
}

pub fn under(root: &Node, origin: (i32, i32), point: (i32, i32)) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    under_into(root, origin, point, &mut path).then_some(path)
}

pub fn drag_target(root: &Node, target: &[usize]) -> Option<Vec<usize>> {
    if scrollbar::at_path(root, target).params & DRAG_TRIGGER != DRAG_TRIGGER {
        return None;
    }
    (0..=target.len()).rev().map(|n| &target[..n]).find(|p| scrollbar::at_path(root, p).params & DRAG_TARGET != 0).map(<[usize]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;

    const XML: &str = r#"<layout><window><frame x="0" y="0" width="200" height="100" params="32769" style="0" name="frame"><children>
        <header x="0" y="0" width="200" height="20" params="257" style="0" name="titlebar"/>
        <container x="0" y="20" width="200" height="80" params="0" style="0" name="content"><children>
          <button x="10" y="10" width="40" height="20" params="0" style="0" name="ok"/>
          <button x="60" y="10" width="40" height="20" params="3" style="0" name="routed"/>
          <scrollbar_slider_bar_vertical x="180" y="0" width="17" height="40" params="33057" style="0" name="slider_bar"/>
        </children></container></children></frame></window></layout>"#;

    #[test]
    fn the_deepest_input_processor_takes_the_press_and_decides_the_drag() {
        let root = Layout::parse(XML, |_| None).unwrap().root;
        let at = |x, y| under(&root, (0, 0), (x, y)).map(|p| (*scrollbar::at_path(&root, &p).name).to_string());
        assert_eq!(at(20, 35).as_deref(), Some("ok"));
        assert_eq!(at(70, 35).as_deref(), Some("content"));
        assert_eq!(at(150, 60).as_deref(), Some("frame"));
        assert_eq!(at(185, 30).as_deref(), Some("slider_bar"));
        let drag = |x, y| under(&root, (0, 0), (x, y)).and_then(|p| drag_target(&root, &p));
        assert_eq!(drag(50, 5), Some(vec![]));
        assert_eq!(drag(185, 30), Some(vec![1, 2]));
        assert_eq!(drag(150, 60), None);
        assert_eq!(drag(20, 35), None);
    }

    #[test]
    fn disabled_elements_pass_the_press_to_what_lies_below() {
        let mut root = Layout::parse(XML, |_| None).unwrap().root;
        root.find_mut("ok").unwrap().state = State::Disabled;
        let path = under(&root, (0, 0), (20, 35)).unwrap();
        assert_eq!(&*scrollbar::at_path(&root, &path).name, "frame");
    }
}
