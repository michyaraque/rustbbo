use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

pub const BUTTONS: &str = "buttons";
pub const MINIMIZE: &str = "minimize";
const ICON: &str = "icon";
const ICON_COLOR: u32 = 0xFFFFFF;
const BUTTON: &str = "button";
const LABEL: &str = "label";
const ICON_VIP: &str = "icon_vip";
const MODERATE_TAG: &str = "moderate";
const BUTTON_DEFAULT: u32 = 0x2D2A27;
const BUTTON_HOVER: u32 = 0x48A4CD;
const BUTTON_HOVER_MODERATE: u32 = 0x993300;
const LABEL_ENABLED: &str = "0xffffff";
const LABEL_DISABLED: &str = "0x585553";

fn button_of(item: &mut Node) -> Option<&mut Node> {
    item.children.iter_mut().find(|c| &*c.name == BUTTON)
}

pub fn paint_button(button: &mut Node) {
    let moderate = button.has_tag(MODERATE_TAG);
    button.color = Some(match button.state {
        State::Hovering | State::Pressed if moderate => BUTTON_HOVER_MODERATE,
        State::Hovering | State::Pressed => BUTTON_HOVER,
        _ => BUTTON_DEFAULT,
    });
    let vip = button.children.iter().any(|c| &*c.name == ICON_VIP && c.visible);
    let label = if button.state == State::Disabled || vip { LABEL_DISABLED } else { LABEL_ENABLED };
    if let Some(text) = button.find_mut(LABEL) {
        text.vars.insert("text_color".into(), label.into());
    }
}

pub fn paint_items(window: &mut Window, container: &str) {
    let Some(list) = window.node_mut(container) else { return };
    for item in &mut list.children {
        if let Some(button) = button_of(item) {
            paint_button(button);
        }
    }
}

pub fn paint_minimize(window: &mut Window) {
    let Some(region) = window.node_mut(MINIMIZE) else { return };
    let over = |node: &Node| matches!(node.state, State::Hovering | State::Pressed);
    let hovered = over(region) || region.children.iter().any(over);
    if let Some(icon) = region.find_mut(ICON) {
        icon.color = Some(if hovered { BUTTON_HOVER } else { ICON_COLOR });
    }
}

pub fn show_button(window: &mut Window, item: &str, visible: bool, enabled: bool) {
    let Some(list) = window.node_mut(BUTTONS) else { return };
    let Some(node) = list.children.iter_mut().find(|c| &*c.name == item) else { return };
    node.visible = visible;
    if let Some(button) = button_of(node) {
        button.state = if enabled { State::Default } else { State::Disabled };
    }
}

pub fn is_disabled(window: &Window, item: &str) -> bool {
    window.root.find(item).and_then(|n| n.children.iter().find(|c| &*c.name == BUTTON)).is_some_and(|b| b.state == State::Disabled)
}

pub fn clicked_button(path: &[String]) -> Option<&str> {
    let at = path.iter().rposition(|p| p == BUTTON)?;
    at.checked_sub(1).map(|i| path[i].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_clicked_item_is_the_parent_of_its_button() {
        assert_eq!(clicked_button(&path(&["", "border", "buttons", "friend", "button", "label"])), Some("friend"));
        assert_eq!(clicked_button(&path(&["buttons", "relationship_grid", "relationship_heart", "button"])), Some("relationship_heart"));
        assert_eq!(clicked_button(&path(&["buttons"])), None);
    }

    #[test]
    fn buttons_take_the_reference_colours_by_state() {
        let mut button = Node { name: BUTTON.into(), ..Node::default() };
        button.children.push(Node { name: LABEL.into(), ..Node::default() });
        paint_button(&mut button);
        assert_eq!((button.color, button.find(LABEL).and_then(|l| l.var("text_color"))), (Some(BUTTON_DEFAULT), Some(LABEL_ENABLED)));
        button.state = State::Hovering;
        paint_button(&mut button);
        assert_eq!(button.color, Some(BUTTON_HOVER));
        button.state = State::Disabled;
        paint_button(&mut button);
        assert_eq!(button.find(LABEL).and_then(|l| l.var("text_color")), Some(LABEL_DISABLED));
    }
}
