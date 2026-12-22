use ui::layout::Node;
use ui::window::{Context, Window};

use crate::host::Notice;

const WINDOW_MARGIN: i32 = 10;
const CHROME: i32 = 40;
const CLOSE: &str = "header_button_close";
const ILLUSTRATION: &str = "illustration";
const LIST: &str = "list";
const LIST_TOP: &str = "list_top";
const LIST_BOTTOM: &str = "list_bottom";
const FILLER: &str = "filler";
pub const LINK: &str = "link";

fn fill(root: &mut Node, name: &str, caption: Option<&str>) {
    match caption.filter(|caption| !caption.is_empty()) {
        Some(caption) => {
            if let Some(node) = root.find_mut(name) {
                node.set_caption(caption);
            }
        }
        None => {
            root.take(name);
        }
    }
}

pub fn build(template: &Node, title: &str, message: String, notice: &Notice) -> Window {
    let mut root = template.clone();
    root.set_caption(title);
    if let Some(n) = root.find_mut("message") {
        n.caption = message;
    }
    fill(&mut root, "subtitle", Some(&notice.subtitle));
    fill(&mut root, LINK, notice.link.as_ref().map(|link| link.caption.as_str()));
    root.take(CLOSE);
    match notice.illustration {
        Some(asset) => {
            if let Some(node) = root.find_mut(ILLUSTRATION) {
                node.vars.insert("asset_uri".into(), asset.into());
            }
        }
        None => {
            root.take(ILLUSTRATION);
        }
    }
    let mut window = Window::new(root).in_context(Context::Popups);
    window.arrange();
    window
}

fn height(root: &Node, name: &str) -> i32 {
    root.find(name).map_or(0, |n| n.rect.h)
}

pub fn illustrate(window: &mut Window, (width, height): (i32, i32)) {
    let root = &mut window.root;
    if let Some(picture) = root.find_mut(ILLUSTRATION) {
        (picture.rect.w, picture.rect.h) = (width, height);
    }
    let Some(top) = root.find_mut(LIST_TOP) else { return };
    top.rect.x = width + WINDOW_MARGIN;
    top.height_limits.0 = height + WINDOW_MARGIN;
    top.children.push(Node { name: FILLER.into(), ..Node::default() });
    let right = top.rect.x + top.rect.w;
    if let Some(bottom) = root.find_mut(LIST_BOTTOM) {
        let height = bottom.rect.h;
        bottom.resize(right, height);
    }
    if let Some(list) = root.find_mut(LIST) {
        list.rect.w = right;
    }
    let height = root.rect.h;
    root.resize(right + 2 * WINDOW_MARGIN, height);
}

fn keep_beside_illustration(root: &mut Node) {
    let Some(top) = root.find_mut(LIST_TOP) else { return };
    let least = top.height_limits.0;
    let taken: i32 = top.children.iter().filter(|child| &*child.name != FILLER).map(|child| child.rect.h).sum();
    if let Some(filler) = top.children.iter_mut().find(|child| &*child.name == FILLER) {
        filler.rect.h = (least - taken).max(0);
    }
}

pub fn resize(window: &mut Window, desktop_height: i32) {
    let root = &window.root;
    let spacing = root.find(LIST).and_then(|l| l.var("spacing")).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let room = desktop_height - 2 * WINDOW_MARGIN - CHROME - height(root, LIST_BOTTOM) - spacing - height(root, "subtitle");
    let message = height(root, "message");
    if let Some(list) = window.root.find_mut("message_list") {
        let width = list.rect.w;
        list.resize(width, message.min(room.max(1)));
    }
    keep_beside_illustration(&mut window.root);
    window.arrange();
    let list = height(&window.root, LIST);
    let width = window.root.rect.w;
    window.root.resize(width, list + CHROME);
    window.arrange();
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    fn node(kind: &str, name: &str, rect: Rect, children: Vec<Node>) -> Node {
        Node { kind: kind.into(), name: name.into(), rect, children, ..Node::default() }
    }

    fn template() -> Node {
        let subtitle = node("container", "subtitle", Rect::new(0, 0, 54, 19), Vec::new());
        let message = node("container", "message", Rect::new(0, 0, 282, 24), Vec::new());
        let messages = node("container", "message_list", Rect::new(0, 19, 291, 24), vec![message]);
        let top = node("itemlist_vertical", LIST_TOP, Rect::new(0, 0, 290, 43), vec![subtitle, messages]);
        let link = node("container", LINK, Rect::new(0, 0, 262, 21), Vec::new());
        let bottom = node("itemlist_vertical", LIST_BOTTOM, Rect::new(0, 43, 290, 21), vec![link]);
        let list = node("itemlist_vertical", LIST, Rect::new(10, 8, 290, 64), vec![top, bottom]);
        let picture = node("static_bitmap", ILLUSTRATION, Rect::new(10, 8, 1, 1), Vec::new());
        node("container", "frame", Rect::new(0, 0, 310, 163), vec![picture, list])
    }

    #[test]
    fn a_plain_notice_has_no_picture_nor_link() {
        let window = build(&template(), "Title", "Text".into(), &Notice { subtitle: "Subtitle".into(), ..Notice::default() });
        assert!([ILLUSTRATION, LINK].iter().all(|name| window.root.find(name).is_none()));
        assert_eq!(window.root.find("subtitle").map(|n| n.caption.as_str()), Some("Subtitle"));
    }

    #[test]
    fn the_picture_widens_the_window_and_keeps_its_height_free() {
        let notice = Notice { illustration: Some("picture"), ..Notice::default() };
        let mut window = build(&template(), "Title", "Text".into(), &notice);
        illustrate(&mut window, (76, 95));
        resize(&mut window, 720);
        assert_eq!(window.root.find(LIST_TOP).map(|n| (n.rect.x, n.rect.h)), Some((86, 105)));
        assert_eq!(window.root.find(LIST_BOTTOM).map(|n| (n.rect.y, n.rect.w)), Some((105, 376)));
        assert_eq!(window.root.rect.w, 396);
    }
}
