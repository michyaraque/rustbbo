use ui::layout::Node;
use ui::skin::State;

use crate::modules::game_wired::variables::{TARGET_CONTEXT, TARGET_FURNI, TARGET_GLOBAL, TARGET_USER};

const TYPES: [(&str, i32); 4] = [("furni", TARGET_FURNI), ("user", TARGET_USER), ("global", TARGET_GLOBAL), ("context", TARGET_CONTEXT)];

fn button(kind: &str) -> String {
    format!("type_{kind}_button")
}

#[derive(Debug)]
pub struct TypePicker {
    selected: &'static str,
    selected_type: i32,
}

impl Default for TypePicker {
    fn default() -> Self {
        Self { selected: TYPES[0].0, selected_type: TYPES[0].1 }
    }
}

impl TypePicker {
    pub fn selected_type(&self) -> i32 {
        self.selected_type
    }

    pub fn set_selected_type(&mut self, node: &mut Node, kind: i32) {
        if let Some((name, _)) = TYPES.iter().find(|(name, id)| *id == kind && node.find(&button(name)).is_some()) {
            self.set_mode(node, name);
        }
    }

    fn set_mode(&mut self, node: &mut Node, kind: &'static str) -> Option<i32> {
        self.selected = kind;
        for (name, _) in TYPES.iter().filter(|(n, _)| *n != kind) {
            if let Some(b) = node.find_mut(&button(name)).filter(|b| b.state != State::Disabled) {
                b.state = State::Default;
            }
        }
        let id = TYPES.iter().find(|(n, _)| *n == kind).map(|(_, id)| *id)?;
        (node.find(&button(kind)).is_some() && id != self.selected_type).then(|| {
            self.selected_type = id;
            id
        })
    }

    pub fn apply(&self, node: &mut Node) {
        if let Some(b) = node.find_mut(&button(self.selected)).filter(|b| b.state != State::Disabled) {
            b.state = State::Pressed;
        }
    }

    pub fn click(&mut self, node: &mut Node, name: &str) -> Option<i32> {
        let kind = TYPES.iter().find(|(n, _)| button(n) == name)?.0;
        self.set_mode(node, kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node() -> Node {
        let child = |name: &str| Node { name: name.into(), kind: "button".into(), ..Node::default() };
        Node { children: vec![child("type_furni_button"), child("type_user_button"), child("type_global_button")], ..Node::default() }
    }

    #[test]
    fn clicking_a_type_reports_it_once_and_keeps_it_pressed() {
        let mut n = node();
        let mut p = TypePicker::default();
        assert_eq!(p.click(&mut n, "type_user_button"), Some(TARGET_USER));
        assert_eq!(p.click(&mut n, "type_user_button"), None);
        p.apply(&mut n);
        assert_eq!(n.find("type_user_button").map(|b| b.state), Some(State::Pressed));
        assert_eq!(p.click(&mut n, "type_context_button"), None);
        p.set_selected_type(&mut n, TARGET_GLOBAL);
        assert_eq!(p.selected_type(), TARGET_GLOBAL);
    }
}
