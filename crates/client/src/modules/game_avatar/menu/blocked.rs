use std::borrow::Cow;

use proto::messages::{RoomUnit, UnitKind};
use ui::window::Window;

use crate::host::State;
use crate::session::social::Social;

const BLOCKED_TEXT: &str = "infostand.blocked_user";
const ITALIC: &str = "italic";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameStyle {
    Plain,
    Blocked,
}

impl NameStyle {
    fn of(social: &Social, kind: UnitKind, user_id: i32) -> Self {
        if kind == UnitKind::User && social.is_blocked(user_id) { Self::Blocked } else { Self::Plain }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName<'a> {
    pub text: Cow<'a, str>,
    pub style: NameStyle,
}

impl<'a> DisplayName<'a> {
    pub fn plain(name: &'a str) -> Self {
        Self { text: Cow::Borrowed(name), style: NameStyle::Plain }
    }

    pub fn of(state: &State, unit: &'a RoomUnit) -> Self {
        let style = NameStyle::of(&state.social, unit.kind, unit.web_id);
        if style == NameStyle::Plain {
            return Self::plain(&unit.name);
        }
        let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(BLOCKED_TEXT)).unwrap_or_default();
        Self { text: Cow::Owned(text), style }
    }

    pub fn write(&self, window: &mut Window, node: &str) {
        window.caption(node, self.text.as_ref());
        if let Some(name) = window.node_mut(node) {
            let italic = self.style == NameStyle::Blocked;
            name.vars.insert(ITALIC.into(), if italic { "true" } else { "false" }.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    #[test]
    fn only_blocked_people_lose_their_name() {
        let mut social = Social::default();
        assert_eq!(NameStyle::of(&social, UnitKind::User, 9), NameStyle::Plain);
        social.blocked.insert(9);
        assert_eq!(NameStyle::of(&social, UnitKind::User, 9), NameStyle::Blocked);
        assert_eq!(NameStyle::of(&social, UnitKind::Pet, 9), NameStyle::Plain);
    }

    #[test]
    fn the_style_reaches_the_window() {
        let node = Node { name: "name".into(), ..Node::default() };
        let mut window = Window::new(Node { children: vec![node], ..Node::default() });
        DisplayName { text: "Blocked".into(), style: NameStyle::Blocked }.write(&mut window, "name");
        assert_eq!(window.root.find("name").map(|n| (n.caption.as_str(), n.var(ITALIC))), Some(("Blocked", Some("true"))));
    }
}
