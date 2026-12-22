use proto::messages::{ModeratedRoom, ModeratorRoomInfo};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::super::field::Field;
use super::super::look::{Look, caption};
use super::super::shelf::Tool;
use super::super::state::ModerationState;
use crate::windows::dropdown::populate;

pub const MESSAGE: &str = "message_input";
pub const TEMPLATES: &str = "msgTemplatesSelect";
const LIST: &str = "list_cont";
const ROOM: &str = "room_cont";
const DETAILS: &str = "room_data";
const EVENT_SPACING: &str = "event_spacing";
const TAGS: &str = "tags_cont";
const KICK: &str = "kick_check";
const LOCK: &str = "lock_check";
const RENAME: &str = "changename_check";
const CAUTION_BUTTON: &str = "send_caution_but";
const MESSAGE_BUTTON: &str = "send_message_but";
const TEXT_MARGIN: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomClick {
    Close,
    Owner,
    Enter,
    Chatlog,
    StaffPage,
    Check(&'static str),
    Message,
    Templates,
    SendCaution,
    SendMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checks {
    pub kick: bool,
    pub lock: bool,
    pub rename: bool,
}

pub struct RoomWindow {
    room_id: i32,
    pub window: Window,
    pub message: Field,
    details: Option<Node>,
    info: Option<ModeratorRoomInfo>,
    fresh: bool,
    dirty: bool,
}

fn classify(path: &[String]) -> Option<RoomClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => RoomClick::Close,
            "owner_name_txt" => RoomClick::Owner,
            "enter_room_but" => RoomClick::Enter,
            "chatlog_but" => RoomClick::Chatlog,
            "edit_in_hk_but" => RoomClick::StaffPage,
            KICK => RoomClick::Check(KICK),
            LOCK => RoomClick::Check(LOCK),
            RENAME => RoomClick::Check(RENAME),
            MESSAGE => RoomClick::Message,
            TEMPLATES => RoomClick::Templates,
            CAUTION_BUTTON => RoomClick::SendCaution,
            MESSAGE_BUTTON => RoomClick::SendMessage,
            _ => return None,
        })
    })
}

fn fit_text(node: &mut Node, name: &str, look: &mut Look) -> i32 {
    let Some(text) = node.find_mut(name) else { return 0 };
    text.rect.h = look.text_height(text) + TEXT_MARGIN;
    text.rect.h
}

fn stack(node: &mut Node) {
    let mut y = node.children.first().map_or(0, |first| first.rect.y);
    for child in node.children.iter_mut().filter(|child| child.visible && child.rect.h > 0) {
        child.rect.y = y;
        y += child.rect.h;
    }
    node.rect.h = y;
}

fn fill_details(details: &mut Node, room: &ModeratedRoom, look: &mut Look) {
    caption(details, "name", &room.name);
    caption(details, "desc", &room.description);
    caption(details, "tags_txt", &room.tags.join(", "));
    fit_text(details, "name", look);
    fit_text(details, "desc", look);
    let height = fit_text(details, "tags_txt", look);
    if let Some(tags) = details.find_mut(TAGS) {
        tags.rect.h = height;
    }
    if room.tags.is_empty() {
        details.take(TAGS);
    }
    stack(details);
}

impl Tool for RoomWindow {
    type Key = i32;

    fn key(&self) -> &i32 {
        &self.room_id
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if std::mem::take(&mut self.fresh) {
            self.show_room(look);
            self.dirty = true;
        }
        if std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl RoomWindow {
    pub fn new(room_id: i32, mut root: Node) -> Self {
        let details = root.take(DETAILS);
        let message = Field::with_placeholder(root.find(MESSAGE).map(|node| node.caption.clone()).unwrap_or_default());
        Self { room_id, window: Window::new(root), message, details, info: None, fresh: false, dirty: true }
    }

    pub fn owner_id(&self) -> Option<i32> {
        self.info.as_ref().map(|info| info.owner_id)
    }

    pub fn receive(&mut self, info: ModeratorRoomInfo, state: &ModerationState) {
        if self.info.is_some() {
            return;
        }
        let window = &mut self.window;
        window.caption("owner_name_txt", info.owner_name.clone());
        window.caption("owner_in_room_txt", if info.owner_in_room { "Yes" } else { "No" });
        window.caption("user_count_txt", info.users.to_string());
        populate(window, TEMPLATES, state.room_message_templates.clone(), -1);
        if !state.permissions.chatlogs {
            window.enable("chatlog_but", false);
        }
        if !state.permissions.room_kick {
            window.enable(KICK, false);
        }
        self.info = Some(info);
        self.fresh = true;
    }

    fn show_room(&mut self, look: &mut Look) {
        let Some(info) = &self.info else { return };
        let Some(room) = &info.room else {
            if let Some(list) = self.window.root.find_mut(LIST) {
                list.children.retain(|child| !matches!(&*child.name, ROOM | EVENT_SPACING));
            }
            return;
        };
        let (Some(mut details), Some(border)) = (self.details.take(), self.window.root.find_mut(ROOM)) else { return };
        fill_details(&mut details, room, look);
        border.rect.h = details.rect.h + 2 * details.rect.y;
        border.children.push(details);
    }

    pub fn allow_sending(&mut self, allowed: bool) {
        if self.info.is_some() {
            self.window.enable(CAUTION_BUTTON, allowed);
            self.window.enable(MESSAGE_BUTTON, allowed);
        }
    }

    pub fn click(&self, path: &[String]) -> Option<RoomClick> {
        self.info.as_ref().and_then(|_| classify(path))
    }

    fn is_checked(&self, name: &str) -> bool {
        self.window.root.find(name).is_some_and(|check| check.state == State::Selected)
    }

    pub fn toggle_check(&mut self, name: &str) {
        let checked = self.is_checked(name);
        self.window.select(name, !checked);
    }

    pub fn checks(&self) -> Checks {
        Checks { kick: self.is_checked(KICK), lock: self.is_checked(LOCK), rename: self.is_checked(RENAME) }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::ModeratorPermissions;
    use ui::skin::Rect;

    use super::*;

    fn named(name: &str) -> Node {
        Node { name: name.into(), ..Node::default() }
    }

    fn window() -> RoomWindow {
        let names = [KICK, LOCK, RENAME, CAUTION_BUTTON, "owner_in_room_txt", "chatlog_but"];
        RoomWindow::new(7, Node { children: names.map(named).into(), ..Node::default() })
    }

    fn info() -> ModeratorRoomInfo {
        ModeratorRoomInfo { room_id: 7, users: 3, owner_in_room: true, owner_id: 5, owner_name: "Alma".into(), room: None }
    }

    #[test]
    fn nothing_answers_until_the_room_arrives() {
        let mut window = window();
        let path = ["enter_room_but".to_owned()];
        assert_eq!((window.click(&path), window.owner_id()), (None, None));
        let state = ModerationState { permissions: ModeratorPermissions::default(), ..ModerationState::default() };
        window.receive(info(), &state);
        assert_eq!((window.click(&path), window.owner_id()), (Some(RoomClick::Enter), Some(5)));
        let disabled = |name: &str| window.window.root.find(name).is_some_and(|node| node.state == State::Disabled);
        assert!(disabled(KICK) && disabled("chatlog_but") && !disabled(LOCK));
    }

    #[test]
    fn checks_are_toggled_one_by_one() {
        let mut window = window();
        window.toggle_check(LOCK);
        window.toggle_check(KICK);
        window.toggle_check(KICK);
        assert_eq!(window.checks(), Checks { kick: false, lock: true, rename: false });
    }

    #[test]
    fn details_are_stacked_without_gaps() {
        let part = |y: i32, h: i32| Node { rect: Rect::new(0, y, 220, h), ..Node::default() };
        let mut details = Node { children: vec![part(0, 18), part(30, 0), part(60, 31)], ..Node::default() };
        stack(&mut details);
        assert_eq!((details.children[2].rect.y, details.rect.h), (18, 49));
    }
}
