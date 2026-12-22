use std::collections::VecDeque;

const LINK: &str = "helpBubble";
const ADD: &str = "add";
const REMOVE: &str = "remove";
const FRIEND_BAR: [(&str, &str); 2] = [("FRIENDS_BAR_ALL_FRIENDS", "icon_all_friends"), ("FRIENDS_BAR_FIND_FRIENDS", "icon_find_friends")];
const TOOLBAR: [(&str, &str); 7] = [
    ("BOTTOM_BAR_BUILDERS_CLUB", "icons_toolbar_builder"),
    ("BOTTOM_BAR_RECEPTION", "icons_toolbar_reception"),
    ("BOTTOM_BAR_NAVIGATOR", "icons_toolbar_navigator"),
    ("BOTTOM_BAR_CATALOGUE", "icons_toolbar_catalogue"),
    ("BOTTOM_BAR_INVENTORY", "icons_toolbar_inventory"),
    ("BOTTOM_BAR_STORIES", "icons_toolbar_stories"),
    ("BOTTOM_BAR_QUESTS", "icons_toolbar_progression"),
];
const MENU: [(&str, &str); 9] = [
    ("BOTTOM_BAR_MEMENU", "MEMENU"),
    ("MEMENU_ACHIEVEMENTS", "achievements"),
    ("MEMENU_CLOTHES", "clothes"),
    ("MEMENU_FORUMS", "forums"),
    ("MEMENU_TALENTS", "talents"),
    ("MEMENU_GUIDE", "guide"),
    ("MEMENU_MAIL", "mail"),
    ("MEMENU_PROFILE", "profile"),
    ("MEMENU_ROOMS", "rooms"),
];
const OTHERS: [(&str, &str); 14] = [
    ("CHAT_INPUT", CHAT_INPUT),
    ("HC_JOIN_BUTTON", "hc_join_button"),
    ("HELP_BUTTON", "help_button"),
    ("SETTINGS_BUTTON", "settings_button"),
    ("CREDITS_BUTTON", "credit_count_button"),
    ("DUCKETS_BUTTON", "ducket_count_button"),
    ("DIAMONDS_BUTTON", "diamond_count_button"),
    ("LOGOUT_BUTTON", "logout_button"),
    ("ROOM_HISTORY_BACK_BUTTON", "button_history_back"),
    ("ROOM_HISTORY_FORWARD_BUTTON", "button_history_forward"),
    ("ROOM_HISTORY_BUTTON", "button_history"),
    ("CHAT_HISTORY_BUTTON", "button_chat_history"),
    ("LIKE_ROOM_BUTTON", "button_like"),
    ("CAMERA_BUTTON", "button_camera"),
];
const CHAT_INPUT: &str = "chat_input";
const CHAT_WINDOW: &str = "bubblecont";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub element: String,
    pub text: String,
}

impl Tip {
    pub fn target(&self) -> &str {
        if self.element == CHAT_INPUT { CHAT_WINDOW } else { &self.element }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Add(Vec<Tip>),
    Remove(String),
}

fn element(key: &str) -> &str {
    let known = FRIEND_BAR.iter().chain(&TOOLBAR).chain(&MENU).chain(&OTHERS);
    known.into_iter().find(|(name, _)| *name == key).map_or(key, |(_, element)| element)
}

pub fn parse(link: &str, text: impl Fn(&str) -> Option<String>) -> Option<Command> {
    let mut parts = link.split('/');
    if parts.next() != Some(LINK) {
        return None;
    }
    let command = parts.next()?;
    let mut parts = parts.peekable();
    let first = *parts.peek()?;
    match command {
        ADD => {
            let mut tips = Vec::new();
            while let (Some(key), Some(message)) = (parts.next(), parts.next()) {
                let text = text(message).unwrap_or_else(|| message.to_owned());
                tips.push(Tip { element: element(key).to_owned(), text });
            }
            Some(Command::Add(tips))
        }
        REMOVE => Some(Command::Remove(first.to_owned())),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub struct Script {
    tips: VecDeque<Tip>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    More,
    Last,
}

impl Script {
    pub fn push(&mut self, tips: Vec<Tip>) {
        self.tips.extend(tips);
    }

    pub fn advance(&mut self) -> Option<(Tip, Step)> {
        let tip = self.tips.pop_front()?;
        Some((tip, if self.tips.is_empty() { Step::Last } else { Step::More }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(key: &str) -> Option<String> {
        (key == "nux.shop").then(|| "Buy things here".to_owned())
    }

    fn tip(element: &str, text: &str) -> Tip {
        Tip { element: element.into(), text: text.into() }
    }

    #[test]
    fn a_link_adds_a_bubble_for_every_pair() {
        let command = parse("helpBubble/add/BOTTOM_BAR_CATALOGUE/nux.shop/custom_thing/Look/odd", text);
        assert_eq!(command, Some(Command::Add(vec![tip("icons_toolbar_catalogue", "Buy things here"), tip("custom_thing", "Look")])));
        assert_eq!(parse("helpBubble/remove/chat_input", text), Some(Command::Remove("chat_input".into())));
        assert_eq!((parse("helpBubble/add", text), parse("navigator/add/a/b", text)), (None, None));
    }

    #[test]
    fn the_chat_is_found_by_its_whole_box() {
        assert_eq!((tip("chat_input", "").target(), tip("rooms", "").target()), (CHAT_WINDOW, "rooms"));
    }

    #[test]
    fn the_last_tip_knows_it_is_the_last() {
        let mut script = Script::default();
        script.push(vec![tip("a", ""), tip("b", "")]);
        assert_eq!(script.advance().map(|(tip, step)| (tip.element, step)), Some(("a".into(), Step::More)));
        assert_eq!(script.advance().map(|(_, step)| step), Some(Step::Last));
        assert_eq!(script.advance(), None);
    }
}
