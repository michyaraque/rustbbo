use crate::layout::Node;
use crate::skin::{Rect, State};

const TITLE: &str = "_DROPLIST_TITLETEXT";
const REGION: &str = "_DROPLIST_REGION";
const ITEM_LIST: &str = "_DROPLIST_ITEMLIST";
const LIST_ITEMS: &str = "_ITEMLIST";
const ITEM_MAX_LENGTH: usize = 200;
const ELLIPSIS: &str = "...";
const OVERFLOW: &str = "overflow_replace";
const CLASSIC_STYLES: std::ops::RangeInclusive<i32> = 0..=3;
const THICK_STYLE: i32 = 3;
const PADDING: Rect = Rect::new(0, 0, 1, 3);
const FRAME: i32 = 4;
const DESKTOP_PADDING: i32 = 30;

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

pub fn item_name(index: usize) -> String {
    format!("item_{index}")
}

pub fn item_index(name: &str) -> Option<usize> {
    name.strip_prefix("item_")?.parse().ok()
}

pub fn expand_view(view: &mut Node, mut items: Vec<Node>, selected: Option<usize>, desktop: Rect) {
    if let Some(region) = view.find_mut(REGION) {
        region.visible = false;
    }
    let Some(list) = view.find(ITEM_LIST) else { return };
    let width = list.rect.w;
    let spacing = list.find_tag(LIST_ITEMS).and_then(|l| l.var("spacing")).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let widest = items.iter().map(|i| i.rect.w).fold(width, i32::max);
    let mut height: i32 = items.iter().map(|i| i.rect.h).sum();
    for item in &mut items {
        let h = item.rect.h;
        item.resize(if widest > width { widest } else { width }, h);
    }
    if widest > width {
        view.resize(view.rect.w + widest - width, view.rect.h);
    }
    if let Some(item) = selected.and_then(|i| items.get_mut(i)) {
        item.state = State::Selected;
    }
    items.push(Node { kind: "container".into(), rect: PADDING, style: view.style, ..Node::default() });
    height += PADDING.h + spacing * items.len() as i32;
    view.resize(view.rect.w, view.rect.h.max(height + FRAME));
    fit_to_desktop(view, desktop);
    let floor = view.rect.h - FRAME;
    let Some(list) = view.find_mut(ITEM_LIST) else { return };
    let w = list.rect.w;
    list.resize(w, list.rect.h.max(floor));
    if let Some(target) = list.find_tag_mut(LIST_ITEMS) {
        target.children = items;
    }
}

pub fn fit_to_desktop(view: &mut Node, desktop: Rect) {
    let r = view.rect;
    let (bottom, desktop_bottom) = (r.y + r.h, desktop.y + desktop.h);
    if bottom > desktop_bottom {
        view.rect.y += desktop_bottom - bottom;
    } else if r.y < desktop.y {
        view.rect.y += r.y - desktop.y;
    }
    let (right, desktop_right) = (r.x + r.w, desktop.x + desktop.w);
    if r.x < desktop.x {
        view.rect.x += r.x - desktop.x;
    } else if right > desktop_right {
        view.rect.x += desktop_right - right;
    }
    if r.h > desktop.h - DESKTOP_PADDING {
        let w = view.rect.w;
        view.resize(w, desktop.h - DESKTOP_PADDING);
        view.rect.y = DESKTOP_PADDING;
    }
}

fn arrow_width(style: i32) -> Option<i32> {
    CLASSIC_STYLES.contains(&style).then_some(if style == THICK_STYLE { 24 } else { 21 })
}

pub fn fit_title(menu: &mut Node) {
    close(menu);
}

fn close(menu: &mut Node) {
    let text = selection(menu).map_or_else(|| menu.caption.clone(), |i| menu.items[i].clone());
    let region = menu.find(REGION).map(|r| r.rect);
    let arrow = arrow_width(menu.style).map(|arrow| menu.rect.w - arrow);
    let Some(title) = menu.find_mut(TITLE) else { return };
    title.visible = true;
    title.caption = text;
    if let Some(region) = region {
        let end = region.x + region.w;
        title.rect.w = (arrow.map_or(end, |arrow| end.min(arrow)) - title.rect.x).max(0);
        if arrow.is_some() {
            title.vars.insert(OVERFLOW.into(), ELLIPSIS.into());
        }
        title.width_limits = (title.rect.w, title.rect.w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{H_STRETCH, V_STRETCH};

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
        assert_eq!((title.visible, title.caption.as_str(), title.rect.w), (true, "Pick", 71));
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

    fn view(spacing: Option<&str>) -> Node {
        let mut items = Node {
            kind: "itemlist_vertical".into(),
            name: "_ITEMLIST".into(),
            rect: Rect::new(0, 0, 36, 14),
            params: H_STRETCH | V_STRETCH,
            tags: vec![LIST_ITEMS.into()],
            ..Node::default()
        };
        if let Some(spacing) = spacing {
            items.vars.insert("spacing".into(), spacing.into());
        }
        let list = Node {
            kind: "scrollable_itemlist_vertical".into(),
            name: ITEM_LIST.into(),
            rect: Rect::new(2, 2, 36, 14),
            params: H_STRETCH,
            children: vec![items],
            ..Node::default()
        };
        let region =
            Node { kind: "region".into(), name: REGION.into(), rect: Rect::new(6, 2, 28, 18), params: H_STRETCH, ..Node::default() };
        Node { kind: "dropmenu".into(), rect: Rect::new(100, 50, 40, 20), children: vec![list, region], ..Node::default() }
    }

    fn item(i: usize, w: i32, h: i32) -> Node {
        Node { kind: "dropmenu_item".into(), name: item_name(i).into(), rect: Rect::new(0, 0, w, h), ..Node::default() }
    }

    fn listed(view: &Node) -> &[Node] {
        &view.find_tag(LIST_ITEMS).unwrap().children
    }

    const DESKTOP: Rect = Rect::new(0, 0, 800, 600);

    #[test]
    fn the_view_grows_to_its_items_plus_padding_and_frame() {
        let mut v = view(None);
        expand_view(&mut v, vec![item(0, 30, 20), item(1, 24, 22)], Some(1), DESKTOP);
        assert_eq!(v.rect, Rect::new(100, 50, 40, 20 + 22 + 3 + 4));
        assert_eq!(v.find(ITEM_LIST).unwrap().rect, Rect::new(2, 2, 36, 45));
        assert!(!v.find(REGION).unwrap().visible);
        let items = listed(&v);
        assert_eq!(items.iter().map(|i| (i.rect.w, i.rect.h)).collect::<Vec<_>>(), vec![(36, 20), (36, 22), (1, 3)]);
        assert_eq!((items[0].state, items[1].state), (State::Default, State::Selected));
    }

    #[test]
    fn spacing_counts_once_per_listed_item_and_short_lists_keep_the_menu_height() {
        let mut spaced = view(Some("2"));
        expand_view(&mut spaced, vec![item(0, 10, 12), item(1, 10, 12)], None, DESKTOP);
        assert_eq!(spaced.rect.h, 12 + 12 + 3 + 2 * 3 + 4);
        let mut short = view(None);
        expand_view(&mut short, vec![item(0, 10, 8)], None, DESKTOP);
        assert_eq!((short.rect.h, short.find(ITEM_LIST).unwrap().rect.h), (20, 16));
    }

    #[test]
    fn a_wider_item_widens_the_view_and_every_item() {
        let mut v = view(None);
        expand_view(&mut v, vec![item(0, 50, 20), item(1, 20, 20)], None, DESKTOP);
        assert_eq!((v.rect.w, v.find(ITEM_LIST).unwrap().rect.w), (54, 50));
        assert!(listed(&v)[..2].iter().all(|i| i.rect.w == 50));
    }

    #[test]
    fn the_view_is_kept_on_the_desktop() {
        let mut low = view(None);
        low.rect = Rect::new(780, 580, 40, 20);
        expand_view(&mut low, vec![item(0, 10, 30)], None, DESKTOP);
        assert_eq!(low.rect, Rect::new(760, 600 - 37, 40, 37));
        let mut tall = view(None);
        expand_view(&mut tall, (0..40).map(|i| item(i, 10, 20)).collect(), None, DESKTOP);
        assert_eq!((tall.rect.y, tall.rect.h), (30, 570));
        assert_eq!(tall.find(ITEM_LIST).unwrap().rect.h, 566);
    }

    #[test]
    fn item_names_round_trip() {
        assert_eq!(item_index(&item_name(7)), Some(7));
        assert_eq!(item_index("_ITEMLIST"), None);
    }
}
