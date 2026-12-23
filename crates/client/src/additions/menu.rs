use ui::layout::Node;
use ui::skin::State;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::text_within;

const ENTRY: &str = "addition_";
const BUTTON: &str = "button";
const LABEL: &str = "label";
const LABEL_STYLE: &str = "u_regular";
const LABEL_SIZE: &str = "11";
const LABEL_ROOM: i32 = 92;
const ICONS: [&str; 2] = ["icon", "icon_vip"];

/// Whose menu it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOwner {
    Unit(i32),
    Furni(i32),
    Friend(i32),
}

/// The menu of a friend that somebody asked for, and what was clicked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FriendMenu {
    pub friend: i32,
    pub beside: ui::skin::Rect,
}

/// The entries added to the menu that is open.
#[derive(Debug, Default)]
pub struct MenuAdditions {
    owner: Option<MenuOwner>,
    labels: Vec<String>,
}

fn is_plain(item: &Node) -> bool {
    let button = item.children.iter().find(|child| &*child.name == BUTTON);
    button.is_some_and(|button| button.children.iter().any(|child| &*child.name == LABEL)) && !item.name.starts_with(ENTRY)
}

fn is_underlined(item: &Node) -> bool {
    item.find(LABEL).is_some_and(|label| label.var("underline") == Some("true"))
}

/// A label cut to what the buttons of a menu can show.
pub fn menu_label(ui: &UiContent, text: &mut TextCache, label: String) -> String {
    let mut node = Node { kind: "text".into(), caption: label, ..Node::default() };
    node.vars.insert("text_style".into(), LABEL_STYLE.into());
    node.vars.insert("font_size".into(), LABEL_SIZE.into());
    text_within(ui, text, &node, LABEL_ROOM)
}

impl MenuAdditions {
    pub fn set(&mut self, owner: MenuOwner, labels: Vec<String>) {
        (self.owner, self.labels) = (Some(owner), labels);
    }

    /// Takes the entries away and says whose menu had them.
    pub fn clear(&mut self) -> Option<MenuOwner> {
        std::mem::take(self).owner
    }

    pub fn labels(&self, owner: MenuOwner) -> &[String] {
        if self.owner == Some(owner) { &self.labels } else { &[] }
    }

    /// Puts the entries at the top of a list of buttons, made like the others of the list.
    pub fn write(&self, owner: MenuOwner, list: &mut Node) {
        Self::remove(list);
        let plain = || list.children.iter().filter(|item| is_plain(item));
        let Some(template) = plain().find(|item| !is_underlined(item)).or_else(|| plain().next()).cloned() else { return };
        for (index, label) in self.labels(owner).iter().enumerate() {
            let mut item = template.clone();
            item.name = format!("{ENTRY}{index}").into();
            item.visible = true;
            if let Some(button) = item.children.iter_mut().find(|child| &*child.name == BUTTON) {
                button.state = State::Default;
                for part in &mut button.children {
                    if &*part.name == LABEL {
                        part.caption.clone_from(label);
                    } else if ICONS.contains(&&*part.name) {
                        part.visible = false;
                    }
                }
            }
            list.children.insert(index, item);
        }
    }

    pub fn remove(list: &mut Node) {
        list.children.retain(|item| !item.name.starts_with(ENTRY));
    }

    pub fn entry(button: &str) -> Option<usize> {
        button.strip_prefix(ENTRY)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Node {
        let label = Node { name: LABEL.into(), caption: "Trade".into(), ..Node::default() };
        let button = Node { name: BUTTON.into(), state: State::Disabled, children: vec![label], ..Node::default() };
        Node { name: name.into(), visible: false, children: vec![button], ..Node::default() }
    }

    #[test]
    fn entries_look_like_the_others_and_only_appear_in_their_menu() {
        let mut list = Node { children: vec![item("trade")], ..Node::default() };
        let mut additions = MenuAdditions::default();
        additions.set(MenuOwner::Unit(3), vec!["Copy the look".into(), "Hide".into()]);
        for _ in 0..2 {
            additions.write(MenuOwner::Unit(3), &mut list);
            assert_eq!(list.children.len(), 3);
        }
        let first = &list.children[0];
        assert_eq!((MenuAdditions::entry(&first.name), first.visible, first.children[0].state), (Some(0), true, State::Default));
        assert_eq!(first.children[0].children[0].caption, "Copy the look");
        additions.write(MenuOwner::Unit(4), &mut list);
        assert_eq!((list.children.len(), MenuAdditions::entry("trade")), (1, None));
    }
}
