use ui::layout::Node;
use ui::window::{Context, Window};

const WINDOW_MARGIN: i32 = 10;
const CHROME: i32 = 40;
const REMOVED: [&str; 3] = ["link", "illustration", "header_button_close"];

pub fn build(template: &Node, title: &str, subtitle: &str, message: String) -> Window {
    let mut root = template.clone();
    root.set_caption(title);
    if let Some(n) = root.find_mut("message") {
        n.caption = message;
    }
    if subtitle.is_empty() {
        root.take("subtitle");
    } else if let Some(n) = root.find_mut("subtitle") {
        n.caption = subtitle.to_string();
    }
    for name in REMOVED {
        root.take(name);
    }
    let mut window = Window::new(root).in_context(Context::Popups);
    window.arrange();
    window
}

fn height(root: &Node, name: &str) -> i32 {
    root.find(name).map_or(0, |n| n.rect.h)
}

pub fn resize(window: &mut Window, desktop_height: i32) {
    let root = &window.root;
    let spacing = root.find("list").and_then(|l| l.var("spacing")).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let room = desktop_height - 2 * WINDOW_MARGIN - CHROME - height(root, "list_bottom") - spacing - height(root, "subtitle");
    let message = height(root, "message");
    if let Some(list) = window.root.find_mut("message_list") {
        list.rect.h = message.min(room.max(1));
    }
    window.arrange();
    let list = height(&window.root, "list");
    let width = window.root.rect.w;
    window.root.resize(width, list + CHROME);
    window.arrange();
}
