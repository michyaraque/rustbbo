use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use super::own::Button;

const CONTENT: &str = "_CONTENT";
const SIGNS_GRID: &str = "signs_grid";
const LABEL_ENABLED: &str = "0xffffff";
const LABEL_DISABLED: &str = "0x585553";
const BUTTON_DEFAULT: u32 = 0x2D2A27;
const BUTTON_HOVER: u32 = 0x48A4CD;
const BUTTON_HOVER_MODERATE: u32 = 0x993300;
const NAME_DEFAULT: &str = "0xffffff";
const NAME_HOVER: &str = "0x91c2ff";
const RELATIONSHIP_ASSETS: [&str; 4] =
    ["relationship_status_none", "relationship_status_heart", "relationship_status_smile", "relationship_status_bobba"];

fn list_bottom(window: &Window) -> Option<i32> {
    window.root.find("buttons").map(|l| l.rect.y + l.rect.h)
}

pub fn menu_window(template: &Node) -> (Window, i32, String) {
    let mut window = Window::new(template.clone()).in_context(Context::Widgets);
    let content = window.root.find_tag(CONTENT).map_or(0, |c| c.rect.h);
    if let Some(border) = window.node_mut("border") {
        border.rect.h = content;
    }
    let gap = content - list_bottom(&window).unwrap_or(content);
    if let Some(name) = window.node_mut("name") {
        name.vars.insert("auto_size".into(), "center".into());
    }
    let respect = window.node_mut("respect").and_then(|n| n.find_mut("label")).map(|l| l.caption.clone()).unwrap_or_default();
    (window, gap, respect)
}

pub fn show_buttons(window: &mut Window, shown: &[&str], hide_icons: bool) {
    let Some(list) = window.node_mut("buttons") else { return };
    for item in &mut list.children {
        item.visible = shown.contains(&&*item.name);
        if !hide_icons || !item.visible {
            continue;
        }
        let Some(button) = item.children.iter_mut().find(|c| &*c.name == "button") else { continue };
        if button.children.iter().any(|c| &*c.name == "label")
            && let Some(icon) = button.children.iter_mut().find(|c| &*c.name == "icon")
        {
            icon.visible = false;
        }
    }
}

pub fn relationship_icon(window: &mut Window, status: i32) {
    let asset = RELATIONSHIP_ASSETS.get(status as usize).copied().unwrap_or(RELATIONSHIP_ASSETS[0]);
    if let Some(icon) = window.node_mut("relationship_status") {
        icon.vars.insert("asset_uri".into(), asset.into());
    }
}

pub fn fit(window: &mut Window, gap: i32) {
    let Some(bottom) = list_bottom(window) else { return };
    let chrome = window.root.rect.h - window.root.find_tag(CONTENT).map_or(0, |c| c.rect.h);
    let Some(border) = window.node_mut("border") else { return };
    let width = border.rect.w;
    border.resize(width, bottom + gap);
    let height = border.rect.h + chrome;
    let root_width = window.root.rect.w;
    window.root.resize(root_width, height);
}

pub fn apply_buttons(window: &mut Window, shown: &[Button]) {
    let Some(list) = window.node_mut("buttons") else { return };
    for item in &mut list.children {
        let spec = shown.iter().find(|b| *b.name == *item.name);
        item.visible = spec.is_some();
        let (Some(spec), Some(button)) = (spec, item.children.iter_mut().find(|c| &*c.name == "button")) else { continue };
        button.state = if spec.enabled { State::Default } else { State::Disabled };
        let labelled = button.children.iter().any(|c| &*c.name == "label");
        for child in &mut button.children {
            match &*child.name {
                "icon" if labelled => child.visible = spec.vip,
                "icon_vip" if spec.vip => child.visible = true,
                _ => {}
            }
        }
    }
}

fn paint_button(button: &mut ui::layout::Node) {
    let moderate = button.has_tag("moderate");
    button.color = Some(match button.state {
        State::Hovering | State::Pressed if moderate => BUTTON_HOVER_MODERATE,
        State::Hovering | State::Pressed => BUTTON_HOVER,
        _ => BUTTON_DEFAULT,
    });
    let vip = button.children.iter().any(|c| &*c.name == "icon_vip" && c.visible);
    let label = if button.state == State::Disabled || vip { LABEL_DISABLED } else { LABEL_ENABLED };
    if let Some(text) = button.find_mut("label") {
        text.vars.insert("text_color".into(), label.into());
    }
}

pub fn shows_vip_icon(window: &Window, item: &str) -> bool {
    window.root.find(item).and_then(|n| n.find("icon_vip")).is_some_and(|i| i.visible)
}

pub fn is_disabled(window: &Window, item: &str) -> bool {
    window.root.find(item).and_then(|n| n.children.iter().find(|c| &*c.name == "button")).is_some_and(|b| b.state == State::Disabled)
}

pub fn paint_states(window: &mut Window) {
    if let Some(list) = window.node_mut("buttons") {
        for item in &mut list.children {
            let Some(button) = item.children.first_mut() else { continue };
            paint_button(button);
        }
    }
    if let Some(grid) = window.node_mut(SIGNS_GRID) {
        for item in &mut grid.children {
            if let Some(button) = item.children.iter_mut().find(|c| &*c.name == "button") {
                paint_button(button);
            }
        }
    }
    let hovered = window.node_mut("profile_link").is_some_and(|n| n.state == State::Hovering);
    if let Some(name) = window.node_mut("name") {
        name.vars.insert("text_color".into(), if hovered { NAME_HOVER } else { NAME_DEFAULT }.into());
    }
}

pub fn clicked_button(path: &[String]) -> Option<String> {
    let at = path.iter().rposition(|p| p == "button")?;
    at.checked_sub(1).map(|i| path[i].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clicked_item_is_the_parent_of_its_button() {
        let path: Vec<String> = ["", "border", "buttons", "friend", "button", "label"].iter().map(|s| s.to_string()).collect();
        assert_eq!(clicked_button(&path).as_deref(), Some("friend"));
        let grid: Vec<String> = ["buttons", "relationship_grid", "relationship_heart", "button"].iter().map(|s| s.to_string()).collect();
        assert_eq!(clicked_button(&grid).as_deref(), Some("relationship_heart"));
        assert_eq!(clicked_button(&["buttons".to_string()]), None);
    }
}
