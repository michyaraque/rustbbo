use ui::layout::Node;
use ui::param::{EXPAND_TO_CHILDREN, INPUT_PROCESSOR};
use ui::skin::Rect;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::windows::dropdown::DropPopup;

const TITLE: &str = "_DROPLIST_TITLETEXT";
const ITEM_LIST: &str = "_DROPLIST_ITEMLIST";
const LIST_ITEMS: &str = "_ITEMLIST";
const ITEM: &str = "droplist_item";

pub fn show(menu: &mut Node, item: Node) {
    if let Some(title) = menu.find_mut(TITLE) {
        title.visible = false;
    }
    let Some(list) = menu.find_mut(ITEM_LIST) else { return };
    let width = list.rect.w;
    list.resize(width, item.rect.h);
    if let Some(items) = list.find_tag_mut(LIST_ITEMS) {
        items.children = vec![item];
    }
}

fn entry(index: usize, content: Node, style: i32, ui: &UiContent) -> Node {
    let mut entry = Node {
        kind: ITEM.into(),
        name: ui::dropmenu::item_name(index).into(),
        rect: Rect::new(0, 0, content.rect.w, content.rect.h),
        params: INPUT_PROCESSOR,
        style,
        ..Node::default()
    };
    ui::expand::expand(&mut entry, &ui.theme.descriptions, &ui.templates);
    entry.children.push(content);
    entry
}

pub fn open(
    ui: &UiContent,
    owner: &Window,
    menu: &'static str,
    items: Vec<Node>,
    selected: Option<usize>,
    desktop: (i32, i32),
) -> Option<DropPopup> {
    let node = owner.root.find(menu)?;
    let mut view = Node {
        kind: node.kind.clone(),
        rect: owner.rect_of(menu)?,
        params: EXPAND_TO_CHILDREN,
        style: node.style,
        color: node.color,
        ..Node::default()
    };
    let entries = items.into_iter().enumerate().map(|(index, item)| entry(index, item, node.style, ui)).collect();
    ui::expand::expand(&mut view, &ui.theme.descriptions, &ui.templates);
    ui::dropmenu::expand_view(&mut view, entries, selected, Rect::new(0, 0, desktop.0, desktop.1));
    let origin = (view.rect.x, view.rect.y);
    (view.rect.x, view.rect.y) = (0, 0);
    let mut window = Window::new(view).in_context(Context::Popups);
    window.origin = origin;
    window.arrange();
    Some(DropPopup { owner: owner.id(), menu, window })
}
