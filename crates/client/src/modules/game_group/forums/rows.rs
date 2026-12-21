use proto::messages::{ForumData, ForumMessageState, ForumSummary, ForumThread};
use ui::layout::Node;
use ui::skin::State;

use super::data::ReadMarks;
use super::texts::Texts;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::html_labels::HtmlLabels;

pub const FORUM_PREFIX: &str = "forum_";
pub const THREAD_PREFIX: &str = "thread_";
pub const GROUP_ICON: &str = "group_icon";
const TEXTS: &str = "texts_container";
const UNREAD: &str = "unread_texts_container";
const BUTTONS: &str = "button_container";
const MARKERS: &str = "left_button_container";
const DETAILS: &str = "details";
const ICON: &str = "icon";
const RELATIVE: &str = "relative(";
const EVEN: u32 = 0xEF_EE_FF;
const ODD: u32 = 0xB2_E6_FA;
const HIDDEN: u32 = 0xAA_AA_AA;
const REMOVED: u32 = 0xFF_B0_A5;
const NO_SUBJECT: &str = "(No Subject)";
pub const HIDE_ICON: &str = "forum_forum_hide";
pub const UNHIDE_ICON: &str = "forum_forum_unhide";

pub struct Look<'a> {
    pub ui: &'a UiContent,
    pub texts: Texts<'a>,
    pub cache: &'a mut TextCache,
}

pub fn set_caption(node: &mut Node, name: &str, text: &str) {
    if let Some(node) = node.find_mut(name) {
        node.set_caption(text);
    }
}

pub fn set_visible(node: &mut Node, name: &str, visible: bool) {
    if let Some(node) = node.find_mut(name) {
        node.visible = visible;
    }
}

pub fn set_icon(node: &mut Node, asset: &str) {
    if let Some(icon) = node.find_mut(ICON) {
        icon.vars.insert("asset_uri".into(), asset.into());
    }
}

fn set_bold(node: &mut Node, name: &str, bold: bool) {
    if let Some(node) = node.find_mut(name) {
        node.vars.insert("bold".into(), if bold { "true" } else { "false" }.into());
    }
}

fn paint(node: &mut Node, name: &str, color: u32) {
    if let Some(node) = node.find_mut(name) {
        node.color = Some(color);
        node.alpha = u8::MAX;
    }
}

fn stripe(index: usize) -> u32 {
    if index.is_multiple_of(2) { EVEN } else { ODD }
}

fn show_counts(node: &mut Node, texts: Texts, total: i32, unread: i32) {
    let (total, new) = (total.to_string(), unread.to_string());
    for (name, key) in [("messages1", "groupforum.view.thread_details1"), ("messages2", "groupforum.view.thread_details2")] {
        set_caption(node, name, &texts.with(key, &[("total_messages", &total), ("new_messages", &new)]));
        set_bold(node, name, unread > 0);
    }
}

pub fn forum_row(forum: &ForumSummary, index: usize, look: &mut Look, labels: &mut HtmlLabels) -> Node {
    let mut row = look.ui.forums.forum_item.root.clone();
    let name = format!("{FORUM_PREFIX}{}", forum.group_id);
    row.color = Some(stripe(index));
    row.alpha = u8::MAX;
    set_caption(&mut row, "header", &forum.name);
    set_bold(&mut row, "header", forum.unread_messages > 0);
    let details = look.texts.with(
        "groupforum.view.forum_details",
        &[
            ("rating", &forum.leaderboard_score.to_string()),
            ("last_author_id", &forum.last_message_author_id.to_string()),
            ("last_author_name", &forum.last_message_author_name),
            ("update_time", &look.texts.ago(forum.last_message_seconds_ago)),
        ],
    );
    if let Some(node) = row.find_mut(DETAILS) {
        labels.attach(node, &format!("details_{name}"), &details, look.ui, look.cache);
    }
    show_counts(&mut row, look.texts, forum.total_messages, forum.unread_messages);
    if let Some(icon) = row.find_mut(GROUP_ICON) {
        icon.name = format!("{GROUP_ICON}_{}", forum.group_id).into();
    }
    row.name = name.into();
    row
}

pub fn is_hidden(state: ForumMessageState) -> bool {
    state.to_wire() > ForumMessageState::RestoredByAdmin.to_wire()
}

fn thread_color(state: ForumMessageState, index: usize) -> u32 {
    match state {
        ForumMessageState::HiddenByAdmin => HIDDEN,
        ForumMessageState::PermanentlyHiddenByMod => REMOVED,
        _ => stripe(index),
    }
}

pub fn moderation_text(texts: Texts, subject: &str, state: ForumMessageState, admin: &str) -> String {
    let by = match state {
        ForumMessageState::HiddenByAdmin => "admin",
        ForumMessageState::PermanentlyHiddenByMod => "staff",
        _ => return String::new(),
    };
    texts.with(&format!("groupforum.view.{subject}_hidden_by_{by}"), &[("admin_name", admin)])
}

fn header_text(thread: &ForumThread, forum: &ForumData, state: ForumMessageState, texts: Texts) -> String {
    if is_hidden(state) && !forum.can_moderate() && !forum.is_staff {
        return moderation_text(texts, "thread", state, &thread.admin_name);
    }
    if thread.header.is_empty() { NO_SUBJECT.to_owned() } else { thread.header.clone() }
}

fn show_marker(node: &mut Node, name: &str, on: bool, moderates: bool, icons: [&str; 2]) {
    let Some(marker) = node.find_mut(name) else { return };
    marker.visible = moderates || on;
    if !moderates {
        marker.state = State::Disabled;
    }
    set_icon(marker, if on { icons[0] } else { icons[1] });
}

fn show_moderation(node: &mut Node, forum: &ForumData, state: ForumMessageState) {
    let moderates = forum.can_moderate() || forum.is_staff;
    if let Some(button) = node.find_mut("delete_thread") {
        let removed = state == ForumMessageState::PermanentlyHiddenByMod;
        button.visible = moderates && (!removed || forum.is_staff);
        set_icon(button, if is_hidden(state) { UNHIDE_ICON } else { HIDE_ICON });
    }
    set_visible(node, "report_thread", moderates || forum.can_report());
}

pub fn thread_row(
    thread: &ForumThread,
    index: usize,
    forum: &ForumData,
    marks: &ReadMarks,
    look: &mut Look,
    labels: &mut HtmlLabels,
) -> Node {
    let mut row = look.ui.forums.thread_item.root.clone();
    let name = format!("{THREAD_PREFIX}{}", thread.thread_id);
    let state = ForumMessageState::from_wire(thread.state);
    let unread = marks.unread(thread);
    for part in [TEXTS, UNREAD, BUTTONS, MARKERS] {
        paint(&mut row, part, thread_color(state, index));
    }
    set_caption(&mut row, "header", &header_text(thread, forum, state, look.texts));
    set_bold(&mut row, "header", unread > 0);
    let details = look.texts.with(
        "groupforum.view.thread_details",
        &[
            ("thread_author_id", &thread.author_id.to_string()),
            ("thread_author_name", &thread.author_name),
            ("last_author_id", &thread.last_message_author_id.to_string()),
            ("last_author_name", &thread.last_message_author_name),
            ("creation_time", &look.texts.ago(thread.created_seconds_ago)),
            ("update_time", &look.texts.ago(thread.last_message_seconds_ago)),
        ],
    );
    if let Some(node) = row.find_mut(DETAILS) {
        labels.attach(node, &format!("details_{name}"), &details, look.ui, look.cache);
    }
    show_counts(&mut row, look.texts, thread.messages, unread);
    show_moderation(&mut row, forum, state);
    let moderates = forum.can_moderate() || forum.is_staff;
    show_marker(&mut row, "thread_lock", thread.locked, moderates, ["forum_forum_locked", "forum_forum_unlocked"]);
    show_marker(&mut row, "thread_pin", thread.sticky, moderates, ["forum_forum_pinned", "forum_forum_unpinned"]);
    row.name = name.into();
    row
}

pub fn stretch(row: &mut Node, width: i32) {
    let spacing = row.var("spacing").and_then(|value| value.parse::<i32>().ok()).unwrap_or(0);
    let gaps = spacing * (row.children.len() as i32 - 1).max(0);
    let is_relative = |node: &Node| node.tags.iter().any(|tag| tag.starts_with(RELATIVE));
    let fixed: i32 = row.children.iter().filter(|child| !is_relative(child)).map(|child| child.rect.w).sum();
    let height = row.rect.h;
    row.rect.w = width;
    if let Some(child) = row.children.iter_mut().find(|child| is_relative(child)) {
        child.resize((width - fixed - gaps).max(0), height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    #[test]
    fn the_texts_take_the_width_the_other_columns_leave() {
        let column = |w: i32, tags: &[&str]| Node {
            rect: Rect::new(0, 0, w, 40),
            tags: tags.iter().map(|tag| (*tag).into()).collect(),
            ..Node::default()
        };
        let mut row = Node {
            rect: Rect::new(0, 0, 500, 40),
            children: vec![column(20, &[]), column(100, &["relative(1)"]), column(50, &[])],
            ..Node::default()
        };
        row.vars.insert("spacing".into(), "1".into());
        stretch(&mut row, 300);
        assert_eq!((row.rect.w, row.children[1].rect.w), (300, 228));
    }

    #[test]
    fn hidden_threads_keep_their_own_colours() {
        assert_eq!((thread_color(ForumMessageState::Default, 0), thread_color(ForumMessageState::RestoredByAdmin, 1)), (EVEN, ODD));
        assert_eq!(thread_color(ForumMessageState::HiddenByAdmin, 0), HIDDEN);
        assert!(is_hidden(ForumMessageState::PermanentlyHiddenByMod) && !is_hidden(ForumMessageState::RestoredByAdmin));
    }
}
