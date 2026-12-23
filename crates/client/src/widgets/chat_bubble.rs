use ui::layout::Node;
use ui::param::{INPUT_PROCESSOR, RESIZE_TO_CHILDREN};

use super::composite::timestamp;

const MESSAGE_INSET: i32 = 5;
const OFFLINE_HEIGHT: i32 = 16;
const AVATAR: &str = "user_avatar";
const WRAPPER: &str = "bubble_wrapper";
const MESSAGES: &str = "message_container";
pub const MESSAGE_REGION: &str = "message_region";
pub const NAME_REGION: &str = "user_name_region";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

pub struct Bubble<'a> {
    pub slot: String,
    pub name: &'a str,
    pub side: Side,
    pub width: i32,
    pub offline: bool,
    pub messages: Vec<Node>,
    pub sent: String,
}

pub struct Templates {
    root: Node,
    message: Node,
    pub habbicon: Node,
}

impl Templates {
    pub fn new(layout: &Node) -> Self {
        let mut root = layout.clone();
        let message = root.take("message_template").unwrap_or_default();
        let mut habbicon = root.take("habbicon_template").unwrap_or_default();
        habbicon.visible = true;
        if let Some(region) = root.find_mut(MESSAGE_REGION) {
            region.params &= !INPUT_PROCESSOR;
        }
        Self { root, message, habbicon }
    }

    fn avatar_width(&self) -> i32 {
        self.root.children.first().map_or(0, |avatar| avatar.rect.w)
    }

    pub fn text(&self, text: &str, width: i32) -> Node {
        let mut node = self.message.clone();
        node.rect.w = width - self.avatar_width() - MESSAGE_INSET;
        text.clone_into(&mut node.caption);
        node
    }

    pub fn build(&self, bubble: Bubble) -> Node {
        let mut root = self.root.clone();
        let (width, avatar_width) = (bubble.width, self.avatar_width());
        root.rect.w = width;
        let avatar_x = match bubble.side {
            Side::Left => 0,
            Side::Right => width - avatar_width,
        };
        if let Some(container) = root.children.first_mut() {
            container.rect.x = avatar_x;
            if let Some(image) = container.find_mut(AVATAR) {
                image.kind = "bitmap".into();
                image.name = bubble.slot.into();
                image.children.clear();
            }
        }
        if let Some(arrow) = root.find_mut("arrow_point") {
            let (zoom, x) = match bubble.side {
                Side::Left => ("-1", avatar_width - arrow.rect.w),
                Side::Right => ("1", avatar_x),
            };
            arrow.vars.insert("zoom_x".into(), zoom.into());
            arrow.rect.x = x;
        }
        let bubble_width = width - avatar_width;
        let Some(wrapper) = root.find_mut(WRAPPER) else { return root };
        wrapper.rect.x = if bubble.side == Side::Right { 0 } else { avatar_width };
        wrapper.rect.w = bubble_width;
        if let Some(name) = wrapper.find_mut("user_name") {
            name.caption = format!("{}:", bubble.name);
        }
        for name in [MESSAGE_REGION, "spaced_message_container", MESSAGES] {
            if let Some(node) = wrapper.find_mut(name) {
                node.rect.w = bubble_width;
            }
        }
        if let Some(container) = wrapper.find_mut(MESSAGES) {
            container.children = bubble.messages;
        }
        if let Some(post) = wrapper.find_mut("post_time") {
            let mut stamp = timestamp();
            stamp.caption = bubble.sent;
            stamp.rect.w = post.rect.w;
            post.children = vec![stamp];
        }
        if let Some(offline) = wrapper.find_mut("offline_placeholder") {
            offline.rect.h = if bubble.offline { OFFLINE_HEIGHT } else { 0 };
            offline.visible = bubble.offline;
        }
        root
    }
}

pub fn fit(root: &mut Node) {
    let Some(bottom) = root.find(WRAPPER).map(|wrapper| wrapper.rect.y + wrapper.rect.h) else { return };
    root.params &= !RESIZE_TO_CHILDREN;
    root.rect.h = bottom;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_starts_at_the_left_of_the_bubble_on_both_sides() {
        let layout = crate::views::fixture(include_str!("../modules/game_messenger/views/illumina_chat_bubble.html"));
        let templates = Templates::new(&layout);
        for (side, wrapper_x) in [(Side::Left, 52), (Side::Right, 0)] {
            let bubble = Bubble {
                slot: "bubble_0".into(),
                name: "Ana",
                side,
                width: 259,
                offline: false,
                messages: vec![templates.text("hello", 259)],
                sent: "4 months ago".into(),
            };
            let root = templates.build(bubble);
            let wrapper = root.find(WRAPPER).unwrap();
            let time = &wrapper.find("post_time").unwrap().children[0];
            assert_eq!((wrapper.rect.x, time.rect.x, time.caption.as_str()), (wrapper_x, 0, "4 months ago"), "{side:?}");
            assert_eq!((&*time.kind, time.var("auto_size")), ("label", None), "{side:?}");
        }
    }
}
