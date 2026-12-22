use ui::layout::Node;
use ui::param::V_STRETCH;
use ui::skin::State;
use ui::window::Window;

use super::view::lowest_point;

const TOP_CONTENT: &str = "top_content";
const SUB_CONTENT: &str = "subContentArea";
const CONTENT_TAG: &str = "_CONTENT";
const SUB_CONTENT_GAP: i32 = 5;
const DO_NOT_DISABLE: &str = "DO_NOT_DISABLE";
const SECTION_BLEND: f32 = 0.5;
const TRADING_TABS: [&str; 2] = ["furni", "collectibles"];
const BUTTONS: [&str; 2] = ["button", "droplist_item"];

pub fn set_sub_view(window: &mut Window, sub: Option<Node>) {
    let (width, min_height) = (window.root.rect.w, window.root.height_limits.0);
    let scaling = sub.is_none();
    window.set_scalable(scaling);
    window.root.resize(width, min_height);
    if let Some(top) = window.root.find_mut(TOP_CONTENT) {
        top.params = if scaling { top.params | V_STRETCH } else { top.params & !V_STRETCH };
    }
    let top_bottom = window.root.find(TOP_CONTENT).map_or(0, |t| t.rect.y + t.rect.h);
    if let Some(area) = window.root.find_mut(SUB_CONTENT) {
        area.visible = !scaling;
        area.children = sub.into_iter().collect();
        area.rect.y = top_bottom + SUB_CONTENT_GAP;
    }
    resize_to_fit_contents(window);
}

pub fn replace_sub_view(window: &mut Window, sub: Node) {
    if let Some(area) = window.root.find_mut(SUB_CONTENT) {
        area.children = vec![sub];
    }
    resize_to_fit_contents(window);
}

fn resize_to_fit_contents(window: &mut Window) {
    if let Some(area) = window.root.find_mut(SUB_CONTENT) {
        area.rect.h = if area.visible { lowest_point(area) } else { 0 };
    }
    let bottom_margin = window.root.margins[3];
    let Some(content) = window.root.find_tag_mut(CONTENT_TAG) else { return };
    content.rect.h = content.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0);
    let height = content.rect.y + content.rect.h + bottom_margin;
    grow_frame(&mut window.root, height);
    window.arrange();
}

fn grow_frame(root: &mut Node, height: i32) {
    let growth = height - root.rect.h;
    root.rect.h = height;
    let size = (root.rect.w, height);
    root.children.iter_mut().filter(|child| !child.has_tag(CONTENT_TAG)).for_each(|child| child.follow_parent(0, growth, size));
}

fn disable_section(node: &mut Node, disabled: bool) {
    if node.has_tag(DO_NOT_DISABLE) {
        return;
    }
    if !BUTTONS.contains(&&*node.kind) {
        if node.children.is_empty() {
            node.blend = if disabled { SECTION_BLEND } else { 1.0 };
        } else {
            node.children.iter_mut().for_each(|c| disable_section(c, disabled));
        }
    }
    node.state = if disabled { State::Disabled } else { State::Default };
}

pub fn disable_non_trading_tabs(window: &mut Window, disabled: bool) {
    if let Some(tabs) = window.root.find_mut("tabs") {
        disable_tab(tabs, disabled);
    }
}

fn disable_tab(node: &mut Node, disabled: bool) {
    if &*node.kind == "tab_container_button" {
        if !TRADING_TABS.contains(&&*node.name) {
            disable_section(node, disabled);
        }
        return;
    }
    node.children.iter_mut().for_each(|c| disable_tab(c, disabled));
}

pub fn tab_disabled(window: &Window, name: &str) -> bool {
    window.root.find("tabs").and_then(|t| t.find(name)).is_some_and(|t| t.state == State::Disabled)
}

#[cfg(test)]
mod tests {
    use ui::param::{H_MOVE, V_MOVE};
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn the_resize_corner_stays_in_its_place_through_a_trade() {
        let named = |name: &str, rect: Rect| Node { name: name.into(), rect, ..Node::default() };
        let content = Node {
            tags: vec![CONTENT_TAG.into()],
            children: vec![named(TOP_CONTENT, Rect::new(0, 0, 300, 200)), named(SUB_CONTENT, Rect::new(0, 200, 300, 0))],
            ..named("content", Rect::new(5, 30, 300, 200))
        };
        let corner = Node { params: H_MOVE | V_MOVE, tags: vec!["_SCALER".into()], ..named("corner", Rect::new(290, 220, 20, 20)) };
        let root = Node { height_limits: (240, 0), margins: [0, 0, 0, 10], children: vec![content, corner], ..named("frame", Rect::new(0, 0, 310, 240)) };
        let mut window = Window::new(root);
        let below = |window: &Window| window.root.rect.h - window.root.find("corner").map_or(0, |corner| corner.rect.y);
        let trade = Node { rect: Rect::new(0, 0, 300, 150), ..Node::default() };
        set_sub_view(&mut window, Some(trade));
        assert_eq!((window.root.rect.h, below(&window)), (395, 20));
        set_sub_view(&mut window, None);
        assert_eq!((window.root.rect.h, below(&window)), (240, 20));
    }
}
