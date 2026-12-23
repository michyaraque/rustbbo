use ui::layout::Node;
use ui::param::{H_CENTER, PARENT_CONTEXT, RESIZE_TO_CHILDREN};

use super::{balloon, countdown, input, progress_indicator, separator};
use crate::content::UiContent;

const WIDGET: &str = "widget";
const WIDGET_TYPE: &str = "widget_type";
const DIGITS: &str = "countdown:digits";
const AVATAR_IMAGE: &str = "avatar_image";
const TIMESTAMP: &str = "updating_timestamp";
const TIMESTAMP_STYLE: i32 = 100;
const TIMESTAMP_COLOR: &str = "0x555555";
const CENTRED_LIST: &str = "itemlist_horizontal";

pub(super) fn timestamp() -> Node {
    Node {
        kind: "label".into(),
        params: PARENT_CONTEXT,
        style: TIMESTAMP_STYLE,
        vars: [("text_color".into(), TIMESTAMP_COLOR.into())].into_iter().collect(),
        ..Node::default()
    }
}

pub fn build(node: &mut Node, ui: &UiContent, localize: &impl Fn(&str) -> String) {
    for child in &mut node.children {
        build(child, ui, localize);
    }
    if &*node.kind != WIDGET {
        return;
    }
    match node.var(WIDGET_TYPE) {
        Some(separator::TYPE) => node.kind = "container".into(),
        Some(balloon::TYPE) => balloon::build(node),
        Some(progress_indicator::TYPE) => progress_indicator::build(node),
        Some(input::TYPE) => input::build(node, &ui.messenger.input.root, localize),
        Some(countdown::TYPE) => {
            let digits = node.var(DIGITS).and_then(|digits| digits.parse().ok()).unwrap_or(countdown::DIGITS);
            node.kind = "container".into();
            node.params |= RESIZE_TO_CHILDREN;
            node.children = vec![countdown::clock(&ui.landing.countdown.root, digits, 0, |key| localize(&format!("${{{key}}}")))];
        }
        Some(TIMESTAMP) => {
            node.kind = "container".into();
            node.children = vec![timestamp()];
        }
        Some(AVATAR_IMAGE) => {
            node.kind = "bitmap".into();
            node.children.clear();
        }
        _ => {}
    }
}

pub fn settle(node: &mut Node) {
    for child in &mut node.children {
        settle(child);
    }
    let width = node.rect.w;
    for list in node.children.iter_mut().filter(|child| &*child.kind == CENTRED_LIST && child.params & H_CENTER == H_CENTER) {
        list.rect.x = width / 2 - list.rect.w / 2;
    }
    match node.var(WIDGET_TYPE) {
        Some(separator::TYPE) => separator::draw(node),
        Some(balloon::TYPE) => balloon::point(node),
        Some(input::TYPE) => input::fit(node),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    #[test]
    fn settling_centres_lists_and_draws_separators() {
        let list = Node { kind: CENTRED_LIST.into(), rect: Rect::new(198, 0, 128, 30), params: H_CENTER, ..Node::default() };
        let vars = [(WIDGET_TYPE.into(), separator::TYPE.into())].into_iter().collect();
        let line = Node { rect: Rect::new(0, 40, 200, 30), vars, ..Node::default() };
        let mut root = Node { rect: Rect::new(0, 0, 498, 100), children: vec![list, line], ..Node::default() };
        settle(&mut root);
        assert_eq!(root.children[0].rect.x, 185);
        assert_eq!(root.children[1].children.len(), 1);
    }
}
