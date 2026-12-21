use ui::layout::Node;

const ITEMS: &str = "_ITEMLIST";
const SPACING: &str = "spacing";
const AUTO_HIDE: &str = "auto_hide_scroll_bar";

pub fn items_mut<'a>(root: &'a mut Node, list: &str) -> Option<&'a mut Node> {
    let outer = root.find_mut(list)?;
    let spacing = outer.vars.get(SPACING).cloned();
    let items = outer.find_tag_mut(ITEMS)?;
    if let Some(spacing) = spacing {
        items.vars.entry(SPACING.into()).or_insert(spacing);
    }
    Some(items)
}

pub fn items<'a>(root: &'a Node, list: &str) -> Option<&'a Node> {
    root.find(list)?.find_tag(ITEMS)
}

pub fn keep_scroll_bar(root: &mut Node, list: &str) {
    if let Some(outer) = root.find_mut(list) {
        outer.vars.insert(AUTO_HIDE.into(), "false".into());
    }
}
