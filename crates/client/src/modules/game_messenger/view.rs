use plugins::events::TextPlace;
use proto::messages::MessageContent;
use ui::layout::Node;
use ui::window::Window;

use super::model::{Avatar, Bubble, Item};
use crate::content::MessengerLayouts;
use crate::widgets::chat_bubble::{self, Side};
use crate::windows::words::{Author, letting_read};

const CLOSE_MINIMIZE_STYLE: i32 = 102;
const ITEM_MARGIN: i32 = 27;
const NOTIFICATION_ICON_WIDTH: i32 = 55;
const PENDING_TEXT: u32 = 9079434;
const CONFIRMED_TEXT: u32 = 0;
const HABBICON_SIZE: i32 = 80;
const HABBICON_BITMAP: &str = "habbicon_bitmap";
const PENDING_BLEND: f32 = 0.45;
const ITEMLIST: &str = "_ITEMLIST";
pub const SEPARATOR: &str = "separator_canvas";

pub fn head_slot(id: i32) -> String {
    format!("head_{id}")
}

pub fn group_slot(id: i32) -> String {
    format!("group_{id}")
}

fn habbicon_slot(item: usize, message: usize) -> String {
    format!("habbicon_{item}_{message}")
}

fn side_of(bubble: &Bubble) -> Side {
    if bubble.own { Side::Left } else { Side::Right }
}

fn habbicon_slots(index: usize, item: &Item) -> impl Iterator<Item = HabbiconSlot> {
    let bubble = if let Item::Bubble(bubble) = item { Some(bubble) } else { None };
    bubble.into_iter().flat_map(move |bubble| {
        bubble.messages.iter().enumerate().filter_map(move |(k, (message, _))| match message {
            MessageContent::Habbicon(id) => Some(HabbiconSlot { name: habbicon_slot(index, k), id: *id, side: side_of(bubble) }),
            MessageContent::Text(_) => None,
        })
    })
}

pub fn bubble_slot(index: usize) -> String {
    format!("bubble_{index}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabbiconSlot {
    pub name: String,
    pub id: i32,
    pub side: Side,
}

struct Templates {
    avatar: Node,
    normal: Node,
    notification: Node,
    invitation: Node,
    info: Node,
    bubble: chat_bubble::Templates,
}

pub struct MessengerView {
    pub window: Window,
    templates: Templates,
    pub overflow: bool,
    pub habbicons: Vec<HabbiconSlot>,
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
        let bubble = chat_bubble::Templates::new(&layouts.chat_bubble.root);
        let mut window = Window::new(root);
        window.visible = false;
        Self {
            window,
            templates: Templates { avatar, normal, notification, invitation, info, bubble },
            overflow: false,
            habbicons: Vec::new(),
        }
    }

    pub fn item_width(&self) -> i32 {
        self.window.root.find("frame").map_or(ITEM_MARGIN, |f| f.rect.w) - ITEM_MARGIN
    }

    pub fn refresh(&mut self, content: &Content, texts: &impl Texts) {
        let width = self.item_width();
        let avatars = self.avatars(content);
        let items: Vec<Node> = content.items.iter().enumerate().map(|(i, item)| self.item(i, item, width, texts)).collect();
        self.habbicons.clear();
        self.habbicons.extend(content.items.iter().enumerate().flat_map(|(i, item)| habbicon_slots(i, item)));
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
                    widget_to_bitmap(badge, group_slot(a.id));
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
        let root = self.templates.bubble.build(chat_bubble::Bubble {
            slot: bubble_slot(index),
            name: &bubble.name,
            side: side_of(bubble),
            width,
            offline: bubble.offline,
            messages: bubble
                .messages
                .iter()
                .enumerate()
                .map(|(k, (message, awaiting))| {
                    let mut node = self.message(message, *awaiting, width, || habbicon_slot(index, k));
                    let author = Author { name: bubble.name.clone(), id: Some(bubble.sender_id), is_mine: bubble.own };
                    letting_read(&mut node, TextPlace::PrivateMessage, &author);
                    node
                })
                .collect(),
            sent: texts.time(bubble.timestamp),
        });
        let mut widget = self.templates.normal.clone();
        widget.rect.w = width;
        widget.children = vec![root];
        widget
    }

    fn message(&self, message: &MessageContent, awaiting: i32, width: i32, slot: impl FnOnce() -> String) -> Node {
        match message {
            MessageContent::Text(text) => {
                let mut node = self.templates.bubble.text(text, width);
                let color = if awaiting > 0 { PENDING_TEXT } else { CONFIRMED_TEXT };
                node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
                node
            }
            MessageContent::Habbicon(_) => {
                let mut node = self.templates.bubble.habbicon.clone();
                node.rect.w = HABBICON_SIZE;
                node.rect.h = HABBICON_SIZE;
                let blend = if awaiting > 0 { PENDING_BLEND } else { 1.0 };
                node.blend = blend;
                if let Some(bitmap) = node.find_mut(HABBICON_BITMAP) {
                    bitmap.name = slot().into();
                    bitmap.blend = blend;
                }
                node
            }
        }
    }

    pub fn fit_bubbles(&mut self) {
        let Some(list) = self.window.root.find_mut("conversation").and_then(|c| c.find_tag_mut(ITEMLIST)) else { return };
        for item in &mut list.children {
            if let Some(root) = item.children.first_mut() {
                chat_bubble::fit(root);
            }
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

    #[test]
    fn every_habbicon_of_a_bubble_gets_its_own_slot() {
        let bubble = Bubble {
            own: true,
            sender_id: 1,
            name: String::new(),
            figure: String::new(),
            messages: vec![(MessageContent::Habbicon(4), 0), (MessageContent::Text("a".into()), 0), (MessageContent::Habbicon(5), 2)],
            timestamp: 0,
            offline: false,
        };
        let slots: Vec<HabbiconSlot> = habbicon_slots(3, &Item::Bubble(bubble)).collect();
        assert_eq!(slots.iter().map(|s| (s.name.as_str(), s.id)).collect::<Vec<_>>(), vec![("habbicon_3_0", 4), ("habbicon_3_2", 5)]);
        assert!(slots.iter().all(|s| s.side == Side::Left));
        assert_eq!(habbicon_slots(0, &Item::Info(String::new())).count(), 0);
    }
}
