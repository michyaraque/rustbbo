use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use super::own::Button;
use crate::widgets::context_menu::buttons;

const CONTENT: &str = "_CONTENT";
const SIGNS_GRID: &str = "signs_grid";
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

pub fn shows_vip_icon(window: &Window, item: &str) -> bool {
    window.root.find(item).and_then(|n| n.find("icon_vip")).is_some_and(|i| i.visible)
}

pub fn paint_states(window: &mut Window) {
    buttons::paint_items(window, buttons::BUTTONS);
    buttons::paint_items(window, SIGNS_GRID);
    buttons::paint_minimize(window);
    let hovered = window.node_mut("profile_link").is_some_and(|n| n.state == State::Hovering);
    if let Some(name) = window.node_mut("name") {
        name.vars.insert("text_color".into(), if hovered { NAME_HOVER } else { NAME_DEFAULT }.into());
    }
}
