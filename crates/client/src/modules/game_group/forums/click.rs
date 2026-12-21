use super::data::Turn;
use super::messages::MESSAGE_PREFIX;
use super::rows::{FORUM_PREFIX, THREAD_PREFIX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadAction {
    Open,
    Delete,
    Report,
    Lock,
    Pin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageAction {
    Author,
    Delete,
    Report,
    Reply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Group,
    Settings,
    Back,
    Post,
    Turn(Turn),
    Forum(i32),
    Thread(i32, ThreadAction),
    Message(i32, MessageAction),
}

fn row_id(path: &[String], prefix: &str) -> Option<i32> {
    path.iter().find_map(|name| name.strip_prefix(prefix)?.parse().ok())
}

fn part<T: Copy>(path: &[String], actions: &[(&str, T)]) -> Option<T> {
    path.iter().rev().find_map(|name| actions.iter().find(|(part, _)| part == name).map(|(_, action)| *action))
}

fn row_click(path: &[String]) -> Option<Click> {
    if let Some(id) = row_id(path, THREAD_PREFIX) {
        let actions = [
            ("header_region", ThreadAction::Open),
            ("unread_region", ThreadAction::Open),
            ("delete_thread", ThreadAction::Delete),
            ("report_thread", ThreadAction::Report),
            ("thread_lock", ThreadAction::Lock),
            ("thread_pin", ThreadAction::Pin),
        ];
        return part(path, &actions).map(|action| Click::Thread(id, action));
    }
    if let Some(id) = row_id(path, MESSAGE_PREFIX) {
        let actions = [
            ("avatar_image", MessageAction::Author),
            ("delete_message", MessageAction::Delete),
            ("report_message", MessageAction::Report),
            ("reply_message", MessageAction::Reply),
        ];
        return part(path, &actions).map(|action| Click::Message(id, action));
    }
    let id = row_id(path, FORUM_PREFIX)?;
    part(path, &[("header_region", Click::Forum(id)), ("unread_region", Click::Forum(id))])
}

pub fn classify(path: &[String]) -> Option<Click> {
    row_click(path).or_else(|| {
        part(
            path,
            &[
                ("header_button_close", Click::Close),
                ("top_click_area", Click::Group),
                ("settings_button", Click::Settings),
                ("back_button", Click::Back),
                ("post_button", Click::Post),
                ("show_first", Click::Turn(Turn::First)),
                ("show_previous", Click::Turn(Turn::Previous)),
                ("show_next", Click::Turn(Turn::Next)),
                ("show_last", Click::Turn(Turn::Last)),
            ],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_forum_actions() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["list", "forum_12", "texts_container", "header_region"])), Some(Click::Forum(12)));
        assert_eq!(classify(&path(&["list", "thread_7", "info_buttons", "thread_pin"])), Some(Click::Thread(7, ThreadAction::Pin)));
        assert_eq!(
            classify(&path(&["list", "message_9", "texts_container", "reply_message"])),
            Some(Click::Message(9, MessageAction::Reply))
        );
        assert_eq!(classify(&path(&["frame", "show_last"])), Some(Click::Turn(Turn::Last)));
        assert_eq!(classify(&path(&["list", "message_9", "msg_container"])), None);
    }
}
