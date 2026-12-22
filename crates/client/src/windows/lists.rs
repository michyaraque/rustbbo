use ui::layout::Node;

const ITEMS: &str = "_ITEMLIST";
const AUTO_HIDE: &str = "auto_hide_scroll_bar";
const SCROLL_BAR: &str = "_SCROLLBAR";

pub fn items_mut<'a>(root: &'a mut Node, list: &str) -> Option<&'a mut Node> {
    root.find_mut(list)?.find_tag_mut(ITEMS)
}

pub fn items<'a>(root: &'a Node, list: &str) -> Option<&'a Node> {
    root.find(list)?.find_tag(ITEMS)
}

pub fn keep_scroll_bar(root: &mut Node, list: &str) {
    if let Some(outer) = root.find_mut(list) {
        outer.vars.insert(AUTO_HIDE.into(), "false".into());
    }
}

pub fn shows_scroll_bar(root: &Node, list: &str) -> bool {
    root.find(list).and_then(|outer| outer.children.iter().find(|child| child.has_tag(SCROLL_BAR))).is_some_and(|bar| bar.visible)
}

pub fn set_row_width(root: &mut Node, list: &str, width: i32) {
    let Some(items) = items_mut(root, list) else { return };
    for row in &mut items.children {
        let height = row.rect.h;
        row.resize(width, height);
    }
}
