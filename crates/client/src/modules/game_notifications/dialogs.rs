use ui::layout::Node;
use ui::window::Window;

use super::incoming::Popup;
use crate::content::help::NotificationLayouts;

const MESSAGE_PADDING: i32 = 20;
const CLOSE_BUTTONS: [&str; 2] = ["close", "header_button_close"];

pub fn closes(path: &[String]) -> bool {
    path.iter().any(|p| CLOSE_BUTTONS.contains(&p.as_str()))
}

pub struct Motd {
    pub window: Window,
    messages: Vec<String>,
    pub placed: bool,
}

impl Motd {
    pub fn new(layouts: &NotificationLayouts, messages: Vec<String>) -> Self {
        Self { window: Window::new(layouts.motd.root.clone()), messages, placed: false }
    }

    pub fn fill(&mut self, layouts: &NotificationLayouts, mut text_height: impl FnMut(&Node) -> i32) {
        let items: Vec<Node> = self
            .messages
            .iter()
            .scan(0, |y, message| {
                let mut item = layouts.motd_item.root.clone();
                let mut height = item.rect.h;
                if let Some(text) = item.find_mut("message_text") {
                    text.caption = message.clone();
                    height = text_height(text) + MESSAGE_PADDING;
                    text.rect.h = height - 2 * text.rect.y;
                }
                item.rect.y = *y;
                item.rect.h = height;
                *y += height;
                Some(item)
            })
            .collect();
        if let Some(list) = self.window.node_mut("message_list") {
            list.children = items;
        }
        self.window.arrange();
    }
}

pub struct PopupDialog {
    pub window: Window,
    pub placed: bool,
}

impl PopupDialog {
    pub fn new(layouts: &NotificationLayouts, popup: &Popup) -> Self {
        let mut root = layouts.popup.root.clone();
        root.set_caption(&popup.title);
        if let Some(n) = root.find_mut("message") {
            n.caption = popup.message.clone();
        }
        if let Some(n) = root.find_mut("illustration") {
            n.vars.insert("asset_uri".into(), popup.image.clone().into());
        }
        let mut window = crate::windows::modal::window(root);
        window.arrange();
        Self { window, placed: false }
    }
}
