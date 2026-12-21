use proto::messages::MessageContent;
use ui::layout::Node;
use ui::window::Window;

use super::model::{Avatar, Bubble, Item};
use crate::content::MessengerLayouts;

const CLOSE_MINIMIZE_STYLE: i32 = 102;
const ITEM_MARGIN: i32 = 27;
const NOTIFICATION_ICON_WIDTH: i32 = 55;
const MESSAGE_INSET: i32 = 5;
const OFFLINE_HEIGHT: i32 = 16;
const PENDING_TEXT: u32 = 9079434;
const CONFIRMED_TEXT: u32 = 0;
const HABBICON_SIZE: i32 = 80;
const ITEMLIST: &str = "_ITEMLIST";
pub const SEPARATOR: &str = "separator_canvas";

pub fn head_slot(id: i32) -> String {
    format!("head_{id}")
}

pub fn bubble_slot(index: usize) -> String {
    format!("bubble_{index}")
}

struct Templates {
    avatar: Node,
    normal: Node,
    notification: Node,
    invitation: Node,
    info: Node,
    bubble: Node,
    message: Node,
    habbicon: Node,
    timestamp: Node,
}

pub struct MessengerView {
    pub window: Window,
    templates: Templates,
    pub overflow: bool,
}

pub struct Content<'a> {
    pub avatars: &'a [Avatar],
    pub first_visible: usize,
    pub current: i32,
    pub items: &'a [Item],
    pub title: String,
    pub separator: Option<String>,
    pub input: &'a str,
    pub focused: bool,
    pub empty_message: String,
    pub submit: String,
}

pub trait Texts {
    fn time(&self, at: i64) -> String;
    fn localize(&self, text: &str) -> String;
}

fn take(root: &mut Node, name: &str) -> Node {
    root.take(name).unwrap_or_default()
}

fn widget_to_bitmap(node: &mut Node, slot: String) {
    node.kind = "bitmap".into();
    node.name = slot.into();
    node.children.clear();
}

impl MessengerView {
    pub fn new(layouts: &MessengerLayouts) -> Self {
        let mut root = layouts.window.root.clone();
        let avatar = root.find_mut("avatar_list").and_then(|l| (!l.children.is_empty()).then(|| l.children.remove(0))).unwrap_or_default();
        let (normal, notification, invitation, info) = (
            take(&mut root, "msg_normal"),
            take(&mut root, "msg_notification"),
            take(&mut root, "msg_invitation"),
            take(&mut root, "msg_info"),
        );
        if let Some(close) = root.find_mut("header_button_close") {
            close.style = CLOSE_MINIMIZE_STYLE;
        }
        if let Some(widget) = root.find_mut("input_widget") {
            let mut input = layouts.input.root.clone();
            let h = input.rect.h;
            input.resize(widget.rect.w, h);
            widget.children = vec![input];
        }
        if let Some(widget) = find_parent_of(&mut root, "separator_label") {
            let canvas = Node {
                kind: "bitmap".into(),
                name: SEPARATOR.into(),
                rect: ui::skin::Rect::new(0, 0, widget.rect.w, widget.rect.h),
                params: ui::param::PARENT_CONTEXT | ui::param::H_STRETCH,
                ..Node::default()
            };
            widget.children.insert(0, canvas);
        }
        if let Some(frame) = root.find("frame").map(|f| f.rect) {
            root.rect.w = frame.x + frame.w;
            root.rect.h = frame.y + frame.h;
        }
        let mut bubble = layouts.chat_bubble.root.clone();
        let message = take(&mut bubble, "message_template");
        let mut habbicon = take(&mut bubble, "habbicon_template");
        habbicon.visible = true;
        let timestamp = layouts.timestamp.root.clone();
        let mut window = Window::new(root);
        window.visible = false;
        Self {
            window,
            templates: Templates { avatar, normal, notification, invitation, info, bubble, message, habbicon, timestamp },
            overflow: false,
        }
    }

    pub fn item_width(&self) -> i32 {
        self.window.root.find("frame").map_or(ITEM_MARGIN, |f| f.rect.w) - ITEM_MARGIN
    }

    pub fn refresh(&mut self, content: &Content, texts: &impl Texts) {
        let width = self.item_width();
        let avatars = self.avatars(content);
        let items: Vec<Node> = content.items.iter().enumerate().map(|(i, item)| self.item(i, item, width, texts)).collect();
        let root = &mut self.window.root;
        if let Some(frame) = root.find_mut("frame") {
            frame.set_caption(&content.title);
        }
        if let Some(list) = root.find_mut("avatar_list") {
            list.children = avatars;
        }
        let overflow = self.layout_avatars(content);
        self.overflow = overflow;
        let root = &mut self.window.root;
        if let Some(left) = root.find_mut("avatars_scroll_left") {
            left.visible = content.first_visible > 0;
        }
        if let Some(right) = root.find_mut("avatars_scroll_right") {
            right.visible = overflow;
        }
        if let Some(label) = root.find_mut("separator_label") {
            label.visible = content.separator.is_some();
            label.caption = content.separator.clone().unwrap_or_default();
        }
        if let Some(list) = root.find_mut("conversation").and_then(|c| c.find_tag_mut(ITEMLIST)) {
            list.children = items;
        }
        if let Some(widget) = root.find_mut("input_widget") {
            let submit_visible = !content.submit.is_empty();
            if let Some(submit) = widget.find_mut("submit") {
                submit.set_caption(&content.submit);
                submit.visible = submit_visible;
            }
            let submit_x = widget.find("submit").filter(|s| s.visible).map(|s| s.rect.x);
            let root_w = widget.children.first().map_or(0, |c| c.rect.w);
            if let Some(input) = widget.find_mut("input") {
                input.caption = content.input.to_string();
                input.vars.insert("caret".into(), if content.focused { "true" } else { "false" }.into());
                input.rect.w = submit_x.unwrap_or(root_w) - input.rect.x * 2;
            }
            if let Some(empty) = widget.find_mut("empty_message") {
                empty.visible = content.input.is_empty();
                empty.caption = content.empty_message.clone();
            }
        }
    }

    fn avatars(&self, content: &Content) -> Vec<Node> {
        content
            .avatars
            .iter()
            .map(|a| {
                let mut node = self.templates.avatar.clone();
                node.name = format!("avatar_{}", a.id).into();
                node.visible = a.visible;
                if let Some(image) = node.find_mut("avatar_image") {
                    widget_to_bitmap(image, head_slot(a.id));
                    image.visible = a.id > 0;
                }
                if let Some(badge) = node.find_mut("group_badge_image") {
                    badge.visible = a.id < 0;
                }
                if let Some(indicator) = node.find_mut("chat_indicator") {
                    indicator.visible = a.indicator;
                }
                if let Some(region) = node.find_mut("avatar_click_region") {
                    region.caption = a.name.clone();
                }
                node
            })
            .collect()
    }

    pub fn follow_frame(&mut self) {
        let root = &mut self.window.root;
        if let Some(frame) = root.find("frame").map(|f| f.rect) {
            (root.rect.w, root.rect.h) = (frame.x + frame.w, frame.y + frame.h);
        }
    }

    fn layout_avatars(&mut self, content: &Content) -> bool {
        let Some(list) = self.window.root.find_mut("avatar_list") else { return false };
        let available = list.rect.w;
        let (mut x, mut index, mut overflow) = (0, 0, false);
        for (node, avatar) in list.children.iter_mut().zip(content.avatars) {
            let selected = avatar.id == content.current;
            let shown = avatar.visible || selected;
            if index < content.first_visible || !shown || overflow {
                node.visible = false;
            } else if x + node.rect.w > available {
                node.visible = false;
                overflow = true;
            } else {
                node.visible = true;
                node.blend = if selected { 1.0 } else { 0.0 };
                node.rect.x = x;
                x += node.rect.w;
            }
            if shown {
                index += 1;
            }
        }
        overflow
    }

    fn item(&self, index: usize, item: &Item, width: i32, texts: &impl Texts) -> Node {
        let mut node = match item {
            Item::Bubble(bubble) => self.bubble(index, bubble, width, texts),
            Item::Notification(text) | Item::Invitation(text) => {
                let mut node = if matches!(item, Item::Notification(_)) {
                    self.templates.notification.clone()
                } else {
                    self.templates.invitation.clone()
                };
                if let Some(content) = node.find_mut("content") {
                    content.rect.w = width - NOTIFICATION_ICON_WIDTH;
                    content.caption = texts.localize(text);
                }
                node
            }
            Item::Info(text) => {
                let mut node = self.templates.info.clone();
                if let Some(content) = node.find_mut("content") {
                    content.width_limits = (width, width);
                    content.rect.w = width;
                    content.caption = texts.localize(text);
                }
                node
            }
        };
        node.name = format!("item_{index}").into();
        let h = node.rect.h;
        node.resize(width, h);
        node
    }

    fn bubble(&self, index: usize, bubble: &Bubble, width: i32, texts: &impl Texts) -> Node {
        let mut root = self.templates.bubble.clone();
        root.rect.w = width;
        let flipped = !bubble.own;
        let avatar_width = root.children.first().map_or(0, |c| c.rect.w);
        if let Some(container) = root.children.first_mut() {
            container.rect.x = if flipped { width - avatar_width } else { 0 };
            if let Some(image) = container.find_mut("user_avatar") {
                widget_to_bitmap(image, bubble_slot(index));
            }
        }
        let avatar_x = if flipped { width - avatar_width } else { 0 };
        if let Some(arrow) = root.find_mut("arrow_point") {
            arrow.vars.insert("zoom_x".into(), if flipped { "1" } else { "-1" }.into());
            arrow.rect.x = if flipped { avatar_x } else { avatar_x + avatar_width - arrow.rect.w };
        }
        let bubble_width = width - avatar_width;
        if let Some(wrapper) = root.find_mut("bubble_wrapper") {
            wrapper.rect.x = if flipped { 0 } else { avatar_width };
            wrapper.rect.w = bubble_width;
            if let Some(name) = wrapper.find_mut("user_name") {
                name.caption = format!("{}:", bubble.name);
            }
            for name in ["message_region", "spaced_message_container", "message_container"] {
                if let Some(n) = wrapper.find_mut(name) {
                    n.rect.w = bubble_width;
                }
            }
            if let Some(container) = wrapper.find_mut("message_container") {
                container.children = bubble.messages.iter().map(|(m, awaiting)| self.message(m, *awaiting, bubble_width)).collect();
            }
            if let Some(post) = wrapper.find_mut("post_time") {
                let mut stamp = self.templates.timestamp.clone();
                stamp.rect.w = post.rect.w;
                stamp.caption = texts.time(bubble.timestamp);
                post.children = vec![stamp];
            }
            if let Some(offline) = wrapper.find_mut("offline_placeholder") {
                offline.rect.h = if bubble.offline { OFFLINE_HEIGHT } else { 0 };
                offline.visible = bubble.offline;
            }
        }
        let mut widget = self.templates.normal.clone();
        widget.rect.w = width;
        widget.children = vec![root];
        widget
    }

    fn message(&self, message: &MessageContent, awaiting: i32, width: i32) -> Node {
        match message {
            MessageContent::Text(text) => {
                let mut node = self.templates.message.clone();
                node.rect.w = width - MESSAGE_INSET;
                node.caption = text.clone();
                let color = if awaiting > 0 { PENDING_TEXT } else { CONFIRMED_TEXT };
                node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
                node
            }
            MessageContent::Habbicon(_) => {
                let mut node = self.templates.habbicon.clone();
                node.rect.w = HABBICON_SIZE;
                node.rect.h = HABBICON_SIZE;
                node
            }
        }
    }

    pub fn fit_bubbles(&mut self) {
        let Some(list) = self.window.root.find_mut("conversation").and_then(|c| c.find_tag_mut(ITEMLIST)) else { return };
        for item in &mut list.children {
            let Some(root) = item.children.first_mut() else { continue };
            let Some(bottom) = root.find("bubble_wrapper").map(|w| w.rect.y + w.rect.h) else { continue };
            root.params &= !ui::param::RESIZE_TO_CHILDREN;
            root.rect.h = bottom;
        }
        self.window.arrange();
    }

    pub fn conversation(&self) -> Option<&Node> {
        self.window.root.find("conversation").and_then(|c| c.find_tag(ITEMLIST))
    }

    pub fn conversation_mut(&mut self) -> Option<&mut Node> {
        self.window.root.find_mut("conversation").and_then(|c| c.find_tag_mut(ITEMLIST))
    }

    pub fn scroll_to_end(&mut self) {
        if let Some(list) = self.conversation_mut() {
            list.scroll = (list.extent - list.rect.h).max(0);
        }
        self.window.arrange();
    }
}

fn find_parent_of<'a>(node: &'a mut Node, name: &str) -> Option<&'a mut Node> {
    if node.children.iter().any(|c| &*c.name == name) {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| find_parent_of(c, name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Avatar(i32),
    ScrollLeft,
    ScrollRight,
    CloseConversation,
    Follow,
    Profile,
    Report,
    Close,
    Habbicon,
    Input,
    Submit,
    Sender(usize),
}

pub fn classify(path: &[String]) -> Option<Click> {
    let last = path.last()?.as_str();
    if last == "avatar_click_region" {
        return path.iter().rev().find_map(|p| p.strip_prefix("avatar_")?.parse().ok()).map(Click::Avatar);
    }
    if last == "user_name_region" {
        return path.iter().rev().find_map(|p| p.strip_prefix("item_")?.parse().ok()).map(Click::Sender);
    }
    Some(match last {
        "avatars_scroll_left" => Click::ScrollLeft,
        "avatars_scroll_right" => Click::ScrollRight,
        "close_conversation_button" => Click::CloseConversation,
        "follow_button" => Click::Follow,
        "profile_button" => Click::Profile,
        "report_button" => Click::Report,
        "header_button_close" => Click::Close,
        "habbicon_button" => Click::Habbicon,
        "input" => Click::Input,
        "submit" => Click::Submit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_avatars_and_buttons() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "frame", "avatar_list", "avatar_7", "avatar_click_region"])), Some(Click::Avatar(7)));
        assert_eq!(classify(&path(&["", "frame", "item_3", "bubble_wrapper", "user_name_region"])), Some(Click::Sender(3)));
        assert_eq!(classify(&path(&["", "frame", "button_strip", "follow_button"])), Some(Click::Follow));
        assert_eq!(classify(&path(&["", "frame", "input_widget", "", "submit"])), Some(Click::Submit));
        assert_eq!(classify(&path(&["", "frame", "conversation"])), None);
    }
}
