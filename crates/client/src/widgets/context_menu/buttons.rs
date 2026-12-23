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
const ARROW_LEFT: &str = "arrow_left";
const ARROW_RIGHT: &str = "arrow_right";
const ARROW_MARGIN: i32 = 8;
const ARROW_ENABLED: u32 = 0xD4D1CD;
const ARROW_DISABLED: u32 = 0x585553;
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

pub fn place_arrows(window: &mut Window, mut text_width: impl FnMut(&Node) -> i32) {
    let Some(list) = window.node_mut(BUTTONS) else { return };
    for button in list.children.iter_mut().filter(|item| item.visible).filter_map(button_of) {
        let is_arrow = |node: &Node| node.has_tag(ARROW_LEFT) || node.has_tag(ARROW_RIGHT);
        let Some(at) = button.children.iter().position(is_arrow) else { continue };
        let Some(label) = button.children.iter().find(|child| &*child.name == LABEL) else { continue };
        let (twice_middle, width) = (2 * label.rect.x + label.rect.w, text_width(label));
        let color = if button.state == State::Disabled { ARROW_DISABLED } else { ARROW_ENABLED };
        let arrow = &mut button.children[at];
        arrow.rect.x = if arrow.has_tag(ARROW_LEFT) {
            (twice_middle - width) / 2 - arrow.rect.w - ARROW_MARGIN
        } else {
            (twice_middle + width) / 2 + ARROW_MARGIN
        };
        arrow.color = Some(color);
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
    fn arrows_go_beside_the_text_of_their_button() {
        let rect = |x: i32, w: i32| ui::skin::Rect::new(x, 0, w, 10);
        let item = |tag: &str| {
            let label = Node { name: LABEL.into(), rect: rect(3, 103), ..Node::default() };
            let arrow = Node { name: ICON.into(), rect: rect(92, 5), tags: vec![tag.into()], ..Node::default() };
            let button = Node { name: BUTTON.into(), children: vec![label, arrow], ..Node::default() };
            Node { children: vec![button], ..Node::default() }
        };
        let list = Node { name: BUTTONS.into(), children: vec![item(ARROW_RIGHT), item(ARROW_LEFT)], ..Node::default() };
        let mut window = Window::new(Node { children: vec![list], ..Node::default() });
        place_arrows(&mut window, |_| 41);
        let list = window.root.find(BUTTONS).unwrap();
        let arrows: Vec<i32> = list.children.iter().filter_map(|item| Some(item.find(ICON)?.rect.x)).collect();
        assert_eq!(arrows, [83, 21]);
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
