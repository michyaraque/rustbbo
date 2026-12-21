use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::flow::{BACK_BUTTON, CONTINUE_BUTTON, Container, ReportKind, TOGGLED, USER_DATA, back_visible};

pub const USER_PREFIX: &str = "user_";
pub const REASON_PREFIX: &str = "reason_";
pub const TOPIC_PREFIX: &str = "topic_";
pub const CHAT_PREFIX: &str = "chat_";
pub const ROOM_REPORT: &str = "room_report";
pub const AVATAR_PREFIX: &str = "avatar_";
pub const REPORTED_AVATAR: &str = "reported_avatar";
pub const MESSAGE: &str = "help_message";
pub const NAME_INPUT: &str = "help_message_name";
pub const EMAIL_INPUT: &str = "help_message_email";
pub const UNLAWFUL_CONFIRM: &str = "unlawful_message_confirm";
pub const INPUTS: [&str; 3] = [MESSAGE, NAME_INPUT, EMAIL_INPUT];

const MESSAGE_HEIGHT: (i32, i32) = (120, 220);
const UNLAWFUL_DESCRIPTION: &str = "${help.cfh.unlawful_activity.reason_description}";
const DEFAULT_DESCRIPTION: &str = "${help.emergency.main.step.one.description}";
const EMPTY_MESSAGE_VAR: &str = "illumina_input:empty_message";
const ROW_PADDING: i32 = 5;

pub struct Templates {
    pub user: Node,
    pub reason: Node,
    pub chat: Node,
}

const ITEMLIST: &str = "_ITEMLIST";

fn list_mut<'a>(root: &'a mut Node, name: &str) -> Option<&'a mut Node> {
    let node = root.find_mut(name)?;
    if node.find_tag(ITEMLIST).is_some() { node.find_tag_mut(ITEMLIST) } else { Some(node) }
}

pub fn list<'a>(root: &'a Node, name: &str) -> Option<&'a Node> {
    let node = root.find(name)?;
    node.find_tag(ITEMLIST).or(Some(node))
}

fn take_prototype(root: &mut Node, list: &str) -> Node {
    list_mut(root, list).and_then(|l| (!l.children.is_empty()).then(|| l.children.remove(0))).unwrap_or_default()
}

fn input_widget(root: &mut Node, name: &str, input: &Node, localize: &impl Fn(&str) -> String) {
    let Some(widget) = root.find_mut(name) else { return };
    let empty = widget.var(EMPTY_MESSAGE_VAR).map(localize).unwrap_or_default();
    let multiline = widget.var("illumina_input:multiline") == Some("true");
    widget.kind = "container".into();
    let mut border = input.clone();
    let (w, h) = (widget.rect.w, widget.rect.h);
    border.resize(w, h);
    border.take("submit");
    if let Some(label) = border.find_mut("empty_message") {
        label.caption = empty;
    }
    if let Some(field) = border.find_mut("input") {
        field.rect.w = w - 2 * field.rect.x;
        if multiline {
            field.rect.h = h - 2 * field.rect.y;
            field.vars.insert("multiline".into(), "true".into());
        }
    }
    widget.children = vec![border];
}

pub fn build(layout: &Node, input: &Node, localize: impl Fn(&str) -> String) -> (Window, Templates) {
    let mut root = layout.clone();
    let templates = Templates {
        user: take_prototype(&mut root, "user_list"),
        reason: take_prototype(&mut root, "reason_list"),
        chat: take_prototype(&mut root, "chat_list"),
    };
    for name in INPUTS {
        input_widget(&mut root, name, input, &localize);
    }
    if let Some(avatar) = root.find_mut("reported_user_avatar") {
        avatar.kind = "container".into();
        avatar.children = vec![Node {
            kind: "bitmap".into(),
            name: REPORTED_AVATAR.into(),
            rect: ui::skin::Rect::new(0, 0, avatar.rect.w, avatar.rect.h),
            ..Node::default()
        }];
    }
    let mut window = crate::windows::modal::window(root);
    window.arrange();
    (window, templates)
}

pub fn show_container(window: &mut Window, container: Container, kind: ReportKind, unlawful: bool, localize: impl Fn(&str) -> String) {
    for name in TOGGLED {
        window.show(name, false);
    }
    window.show(CONTINUE_BUTTON, container.needs_continue());
    window.show(USER_DATA, container.needs_user_data());
    window.show(BACK_BUTTON, back_visible(container, kind));
    window.show(container.node(), true);
    if container == Container::Message {
        window.show("unlawful_message_content", unlawful);
        if let Some(m) = window.node_mut(MESSAGE) {
            let height = if unlawful { MESSAGE_HEIGHT.0 } else { MESSAGE_HEIGHT.1 };
            let width = m.rect.w;
            m.resize(width, height);
            if let Some(border) = m.children.first_mut() {
                border.resize(width, height);
            }
            if let Some(field) = m.find_mut("input") {
                field.rect.h = height - 2 * field.rect.y;
            }
        }
        window.caption("message_container_description", localize(if unlawful { UNLAWFUL_DESCRIPTION } else { DEFAULT_DESCRIPTION }));
    }
}

pub fn set_back_visible(window: &mut Window, container: Container, kind: ReportKind) {
    window.show(BACK_BUTTON, back_visible(container, kind));
}

pub struct UserRow {
    pub user_id: i32,
    pub name: String,
    pub room: String,
    pub selected: bool,
}

pub fn fill_users(window: &mut Window, template: &Node, rows: &[UserRow]) {
    let items = rows
        .iter()
        .map(|row| {
            let mut item = template.clone();
            item.name = format!("{USER_PREFIX}{}", row.user_id).into();
            if let Some(n) = item.find_mut("user_name") {
                n.caption = row.name.clone();
            }
            if let Some(n) = item.find_mut("room_name") {
                n.caption = row.room.clone();
            }
            if let Some(n) = item.find_mut("user_bg") {
                n.blend = if row.selected { 1.0 } else { 0.0 };
            }
            if let Some(n) = item.find_mut("user_avatar") {
                n.kind = "bitmap".into();
                n.name = format!("{AVATAR_PREFIX}{}", row.user_id).into();
            }
            item
        })
        .collect();
    set_list(window, "user_list", items);
}

pub fn select_user(window: &mut Window, user_id: i32) {
    let selected = format!("{USER_PREFIX}{user_id}");
    let Some(list) = list_mut(&mut window.root, "user_list") else { return };
    for item in &mut list.children {
        let on = *item.name == *selected;
        if let Some(bg) = item.find_mut("user_bg") {
            bg.blend = if on { 1.0 } else { 0.0 };
        }
    }
}

pub fn fill_rows(window: &mut Window, template: &Node, rows: &[(String, String)], text_height: &mut impl FnMut(&Node) -> i32) {
    let items = rows
        .iter()
        .map(|(name, caption)| {
            let mut item = template.clone();
            item.name = name.clone().into();
            if let Some(n) = item.find_mut("name") {
                n.caption = caption.clone();
                let h = text_height(n);
                if n.rect.h < h {
                    n.rect.h = h + ROW_PADDING;
                }
                let (y, h) = (n.rect.y, n.rect.h);
                if item.rect.h < h + y * 2 + ROW_PADDING {
                    let w = item.rect.w;
                    item.resize(w, h + y * 2 + ROW_PADDING);
                }
            }
            item
        })
        .collect();
    set_list(window, "reason_list", items);
}

pub fn fill_chats<F: FnMut(&Node) -> i32>(window: &mut Window, template: &Node, rows: &[(u32, String, bool)], mut text_height: Option<F>) {
    let items = rows
        .iter()
        .map(|(index, text, selected)| {
            let mut item = template.clone();
            item.name = format!("{CHAT_PREFIX}{index}").into();
            let mut fitted = None;
            if let Some(n) = item.find_mut("chat_text") {
                n.caption = text.clone();
                if let Some(text_height) = text_height.as_mut() {
                    let h = text_height(n);
                    if n.rect.h < h {
                        n.rect.h = h + ROW_PADDING;
                    }
                    fitted = Some(n.rect.h + n.rect.y * 2);
                }
            }
            if let Some(h) = fitted.filter(|&h| item.rect.h < h) {
                item.rect.h = h;
            }
            if let Some(n) = item.find_mut("chat_check") {
                n.state = if *selected { State::Selected } else { State::Default };
            }
            item
        })
        .collect();
    set_list(window, "chat_list", items);
}

pub fn check(window: &mut Window, index: u32, selected: bool) {
    let name = format!("{CHAT_PREFIX}{index}");
    if let Some(n) = window.node_mut(&name).and_then(|item| item.find_mut("chat_check")) {
        n.state = if selected { State::Selected } else { State::Default };
    }
}

fn set_list(window: &mut Window, list: &str, items: Vec<Node>) {
    if let Some(l) = list_mut(&mut window.root, list) {
        l.children = items;
        l.scroll = 0;
    }
    window.arrange();
}

pub struct UserData<'a> {
    pub kind: ReportKind,
    pub name: &'a str,
    pub avatar: bool,
}

pub fn set_user_data(window: &mut Window, data: UserData) {
    let room = data.kind == ReportKind::Room;
    let forum = matches!(data.kind, ReportKind::ForumThread | ReportKind::ForumMessage);
    window.show("reported_user_avatar", !room && !forum && data.avatar);
    window.show("user_info_title", !room && !forum);
    window.show("reported_user_name", !forum);
    window.caption("reported_user_name", data.name);
}

pub fn set_inputs(window: &mut Window, values: [&str; 3], focused: Option<usize>) {
    for (i, name) in INPUTS.into_iter().enumerate() {
        let Some(widget) = window.node_mut(name) else { continue };
        if let Some(field) = widget.find_mut("input") {
            field.caption = values[i].to_string();
            field.vars.insert("caret".into(), if focused == Some(i) { "true" } else { "false" }.into());
        }
        if let Some(empty) = widget.find_mut("empty_message") {
            empty.visible = values[i].is_empty();
        }
    }
}

fn indexed<T: std::str::FromStr>(path: &[String], prefix: &str) -> Option<T> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Back,
    Continue,
    HelpTopics,
    UserReport,
    Account,
    Faq,
    SanctionInfo,
    ReportsStatus,
    Licenses,
    GuideHelp(&'static str),
    Submit,
    User(i32),
    Category(usize),
    Topic(usize),
    RoomReport,
    Chat(u32),
    Input(usize),
    Confirm,
}

pub fn classify(path: &[String]) -> Option<Click> {
    if let Some(i) = INPUTS.iter().position(|n| path.iter().any(|p| p == n)) {
        return Some(Click::Input(i));
    }
    if let Some(id) = indexed(path, USER_PREFIX) {
        return Some(Click::User(id));
    }
    if let Some(i) = indexed(path, REASON_PREFIX) {
        return Some(Click::Category(i));
    }
    if let Some(i) = indexed(path, TOPIC_PREFIX) {
        return Some(Click::Topic(i));
    }
    if let Some(i) = indexed(path, CHAT_PREFIX) {
        return Some(Click::Chat(i));
    }
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Click::Close,
            BACK_BUTTON => Click::Back,
            CONTINUE_BUTTON => Click::Continue,
            "button_habbo_help" => Click::HelpTopics,
            "button_user_report" | "change_user" => Click::UserReport,
            "button_account" => Click::Account,
            "faq_link" => Click::Faq,
            "sanction_info_link" => Click::SanctionInfo,
            "reports_status" => Click::ReportsStatus,
            "third_party_licenses_link" => Click::Licenses,
            "tour_button" => Click::GuideHelp("tour"),
            "instructions_button" => Click::GuideHelp("instructions"),
            "safetybooklet_link" => Click::GuideHelp("safety booklet"),
            "habboway_link" => Click::GuideHelp("way"),
            "submit_button" => Click::Submit,
            ROOM_REPORT => Click::RoomReport,
            UNLAWFUL_CONFIRM => Click::Confirm,
            _ => return None,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn list_rows_and_buttons_resolve_to_clicks() {
        assert_eq!(classify(&path(&["", "", "chat_container", "chat_list", "chat_7", "chat_check"])), Some(Click::Chat(7)));
        assert_eq!(classify(&path(&["", "", "users_container", "user_list", "user_42", "user_bg"])), Some(Click::User(42)));
        assert_eq!(classify(&path(&["", "", "reason_container", "reason_list", "topic_1"])), Some(Click::Topic(1)));
        assert_eq!(classify(&path(&["", "", "start_container", "", "button_user_report"])), Some(Click::UserReport));
        assert_eq!(classify(&path(&["", "", "message_container", "help_message", "", "input"])), Some(Click::Input(0)));
        assert_eq!(classify(&path(&["", "", "back_button"])), Some(Click::Back));
        assert_eq!(classify(&path(&["", ""])), None);
    }
}
