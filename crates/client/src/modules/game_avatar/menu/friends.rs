use proto::messages::{RoomUnit, UnitKind};
use ui::animation::Fading;

use super::blocked::DisplayName;
use super::{name, tag};
use crate::host::{Frame, State};

#[derive(Default)]
pub struct FriendNames {
    tags: Vec<(String, name::NameTag)>,
}

impl FriendNames {
    pub fn arrived(&mut self, state: &mut State, units: &[RoomUnit], now_ms: f64) {
        for unit in units {
            if state.social.is_blocked(unit.web_id)
                || !state.friends.values().any(|f| f.name == unit.name)
                || self.tags.iter().any(|(n, _)| *n == unit.name)
            {
                continue;
            }
            let relationship = tag::relationship(state, UnitKind::User, unit.web_id);
            let shown =
                name::Shown { index: unit.index, user_id: unit.web_id, name: DisplayName::plain(&unit.name), kind: UnitKind::User, fading: Fading::Fades, relationship };
            if let Some(shown) = tag::build(state, shown, now_ms) {
                self.tags.push((unit.name.clone(), shown.friend()));
            }
        }
    }

    pub fn left(&mut self, index: i32) {
        if let Some(at) = self.tags.iter().position(|(_, t)| t.index == index) {
            self.tags.remove(at);
        }
    }

    pub fn menu_opened(&mut self, user_id: i32) {
        if let Some(at) = self.tags.iter().position(|(_, t)| t.user_id == user_id) {
            self.tags.remove(at);
        }
    }

    pub fn clear(&mut self) {
        self.tags.clear();
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame, now_ms: f64) {
        self.tags.retain_mut(|(_, t)| tag::paint(t, state, frame, now_ms));
    }

    #[cfg(test)]
    fn names(&self) -> Vec<&str> {
        self.tags.iter().map(|(n, _)| n.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::layout::Node;

    fn tag(index: i32, user_id: i32) -> name::NameTag {
        let shown = name::Shown { index, user_id, name: DisplayName::plain(""), kind: UnitKind::User, fading: Fading::Fades, relationship: 0 };
        name::NameTag::new(&Node::default(), shown, 0.0).friend()
    }

    fn names() -> FriendNames {
        FriendNames { tags: vec![("Ana".into(), tag(1, 10)), ("Leo".into(), tag(2, 20))] }
    }

    #[test]
    fn a_friend_leaving_takes_its_name_away() {
        let mut names = names();
        names.left(1);
        assert_eq!(names.names(), ["Leo"]);
    }

    #[test]
    fn opening_a_friends_menu_replaces_its_name() {
        let mut names = names();
        names.menu_opened(20);
        assert_eq!(names.names(), ["Ana"]);
    }
}
