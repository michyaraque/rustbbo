use plugins::events::TextPlace;
use proto::messages::{ForumData, ForumMessage, ForumMessageState};
use ui::layout::Node;

use super::markup::{Block, blocks};
use super::rows::{HIDE_ICON, Look, UNHIDE_ICON, is_hidden, moderation_text, set_caption, set_icon, set_visible};
use crate::windows::html_labels::HtmlLabels;
use crate::windows::words::{Author, letting_read};

pub const MESSAGE_PREFIX: &str = "message_";
pub const FIGURE_PREFIX: &str = "figure_";
const CONTAINER: &str = "msg_container";
const TEXTS: &str = "message_text_container";
const TEXT: &str = "message_text";
const HEADER: &str = "texts_container";
const AUTHOR: &str = "avatar_image";
const AVATAR: &str = "avatar_widget";
const BADGE: &str = "badge_widget";
const BITMAP: &str = "bitmap";
const TOP: i32 = 2;
const QUOTE_INDENT: i32 = 20;
const QUOTE_COLOR: u32 = 0xCC_CC_CC;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Unread,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBody {
    pub id: i32,
    pub figure: String,
    blocks: Vec<Block>,
    author: Author,
}

fn colors(state: ForumMessageState, freshness: Freshness) -> (u32, u32) {
    match (freshness, state) {
        (Freshness::Unread, _) => (0xFF_F4_D9, 0xC6_EF_F9),
        (Freshness::Read, ForumMessageState::HiddenByAdmin) => (0xE9_E9_E0, 0xD7_D7_CF),
        (Freshness::Read, ForumMessageState::PermanentlyHiddenByMod) => (0xFF_C6_BA, 0xFF_DF_D2),
        (Freshness::Read, _) => (0xFF_FF_FF, 0xC6_EF_F9),
    }
}

fn paint(node: &mut Node, name: &str, color: u32) {
    if let Some(node) = node.find_mut(name) {
        node.color = Some(color);
        node.alpha = u8::MAX;
    }
}

fn body(message: &ForumMessage, forum: &ForumData, freshness: Freshness, look: &Look) -> Vec<Block> {
    let state = ForumMessageState::from_wire(message.state);
    let removed = state == ForumMessageState::PermanentlyHiddenByMod && !forum.is_staff;
    let concealed = freshness == Freshness::Read && (removed || (is_hidden(state) && !forum.can_moderate()));
    if concealed {
        vec![Block { html: moderation_text(look.texts, "message", state, &message.admin_name), quoted: false }]
    } else {
        blocks(&message.text)
    }
}

fn show_buttons(row: &mut Node, forum: &ForumData, state: ForumMessageState, freshness: Freshness) {
    if let Some(button) = row.find_mut("delete_message") {
        let hidden = freshness == Freshness::Read && is_hidden(state);
        let removed = freshness == Freshness::Read && state == ForumMessageState::PermanentlyHiddenByMod;
        button.visible = forum.can_moderate() && (!removed || forum.is_staff);
        set_icon(button, if hidden { UNHIDE_ICON } else { HIDE_ICON });
    }
    set_visible(row, "report_message", forum.can_report());
    set_visible(row, "reply_message", forum.can_post_message());
}

pub fn message_row(message: &ForumMessage, forum: &ForumData, freshness: Freshness, look: &Look) -> (Node, MessageBody) {
    let mut row = look.ui.forums.message_item.root.clone();
    row.name = format!("{MESSAGE_PREFIX}{}", message.message_id).into();
    let state = ForumMessageState::from_wire(message.state);
    let (background, author) = colors(state, freshness);
    paint(&mut row, CONTAINER, background);
    paint(&mut row, AUTHOR, author);
    set_caption(&mut row, "date", &look.texts.ago(message.created_seconds_ago));
    set_caption(&mut row, "reply_num", &format!("#{}", message.message_index + 1));
    if let Some(number) = row.find_mut("reply_num") {
        number.width_limits.0 = number.rect.w;
    }
    set_caption(&mut row, "author", &message.author_name);
    set_caption(&mut row, "author_post_count", &format!("{} {}", message.author_post_count, look.texts.get("messageboard.messages")));
    set_visible(&mut row, BADGE, false);
    if let Some(avatar) = row.find_mut(AVATAR) {
        avatar.kind = BITMAP.into();
        avatar.name = format!("{FIGURE_PREFIX}{}", message.message_id).into();
    }
    show_buttons(&mut row, forum, state, freshness);
    let author = Author { name: message.author_name.clone(), id: Some(message.author_id), is_mine: false };
    let blocks = body(message, forum, freshness, look);
    let body = MessageBody { id: message.message_id, figure: message.author_figure.clone(), blocks, author };
    (row, body)
}

pub fn fit(row: &mut Node, body: &MessageBody, width: i32, look: &mut Look, labels: &mut HtmlLabels) {
    let (template, mut top) = (look.ui.forums.message_item.root.find(TEXT), TOP);
    let header = row.find(HEADER).map_or(0, |header| header.rect.h);
    row.resize(width, row.rect.h);
    if let (Some(template), Some(texts)) = (template, row.find_mut(TEXTS)) {
        let available = texts.rect.w - template.rect.x;
        texts.children.clear();
        for (index, block) in body.blocks.iter().enumerate() {
            let mut node = template.clone();
            node.rect.w = available;
            if block.quoted {
                node.rect.x += QUOTE_INDENT;
                node.rect.w -= 2 * QUOTE_INDENT;
                node.color = Some(QUOTE_COLOR);
                node.alpha = u8::MAX;
                node.background = true;
            }
            letting_read(&mut node, TextPlace::ForumMessage, &body.author);
            labels.attach(&mut node, &format!("text_{}_{index}", body.id), &block.html, look.ui, look.cache);
            node.name = format!("{TEXT}_{index}").into();
            node.rect.y = top;
            top += node.rect.h;
            texts.children.push(node);
        }
        texts.rect.h = top.max(texts.height_limits.0);
        top = texts.rect.h;
    }
    row.resize(width, header + top);
}
