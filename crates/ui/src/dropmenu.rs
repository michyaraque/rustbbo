use crate::layout::Node;

const TITLE: &str = "_DROPLIST_TITLETEXT";
const REGION: &str = "_DROPLIST_REGION";
const ITEM_MAX_LENGTH: usize = 200;
const ELLIPSIS: &str = "...";

pub fn populate(menu: &mut Node, items: Vec<String>) {
    menu.items = items;
    menu.selection = None;
    close(menu);
}

pub fn select(menu: &mut Node, index: usize) -> bool {
    if index >= menu.items.len() {
        return false;
    }
    menu.selection = Some(index);
    close(menu);
    true
}

pub fn selection(menu: &Node) -> Option<usize> {
    menu.selection.filter(|&i| i < menu.items.len())
}

pub fn item_text(text: &str) -> String {
    match text.char_indices().nth(ITEM_MAX_LENGTH) {
        Some((cut, _)) => format!("{}{ELLIPSIS}", &text[..cut]),
        None => text.to_string(),
    }
}

fn close(menu: &mut Node) {
    let text = selection(menu).map_or_else(|| menu.caption.clone(), |i| menu.items[i].clone());
    let region = menu.find(REGION).map(|r| r.rect);
    let Some(title) = menu.find_mut(TITLE) else { return };
    title.visible = true;
    title.caption = text;
    if let Some(region) = region {
        title.rect.w = (region.x + region.w - title.rect.x).max(0);
        title.width_limits = (title.rect.w, title.rect.w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::Rect;

    fn menu() -> Node {
        let title = Node { kind: "label".into(), name: TITLE.into(), rect: Rect::new(10, 4, 10, 14), visible: false, ..Node::default() };
        let region = Node { kind: "region".into(), name: REGION.into(), rect: Rect::new(6, 2, 90, 18), ..Node::default() };
        Node { kind: "dropmenu".into(), rect: Rect::new(0, 0, 102, 21), children: vec![title, region], ..Node::default() }
    }

    #[test]
    fn populate_shows_caption_until_an_item_is_selected() {
        let mut m = menu();
        m.caption = "Pick".into();
        populate(&mut m, vec!["All".into(), "Floor".into()]);
        let title = m.find(TITLE).unwrap();
        assert_eq!((title.visible, title.caption.as_str(), title.rect.w), (true, "Pick", 86));
        assert!(select(&mut m, 1));
        assert_eq!(m.find(TITLE).unwrap().caption, "Floor");
        assert_eq!(selection(&m), Some(1));
        assert!(!select(&mut m, 2));
        populate(&mut m, vec!["Any".into()]);
        assert_eq!(selection(&m), None);
    }

    #[test]
    fn long_items_are_cut() {
        let long = "x".repeat(205);
        assert_eq!(item_text(&long), format!("{}...", "x".repeat(200)));
        assert_eq!(item_text("short"), "short");
    }
}
