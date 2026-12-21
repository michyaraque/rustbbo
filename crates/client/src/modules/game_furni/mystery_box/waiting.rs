use assets::gamedata::Variables;
use proto::messages::MysteryBoxKeys;
use ui::layout::Node;
use ui::window::Window;

use super::colors::tint;
use crate::windows::modal;

const BOX: [&str; 2] = ["mysterybox_box_base", "mysterybox_box_overlay"];
const KEY: [&str; 2] = ["mysterybox_key_base", "mysterybox_key_overlay"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    BoxOwner,
    KeyHolder,
}

impl Role {
    fn text(self, texts: &Variables, name: &str) -> String {
        let role = match self {
            Self::BoxOwner => "owner",
            Self::KeyHolder => "other",
        };
        texts.get(&format!("mysterybox.dialog.{role}.{name}")).unwrap_or_default()
    }
}

fn show_item(root: &mut Node, [base, overlay]: [&str; 2], assets: [&str; 2], color: Option<u32>) {
    for (name, asset) in [(base, assets[0]), (overlay, assets[1])] {
        if let Some(node) = root.find_mut(name) {
            node.vars.insert("asset_uri".into(), asset.into());
        }
    }
    if let (Some(node), Some(color)) = (root.find_mut(base), color) {
        node.color = Some(color);
    }
}

pub fn build(layout: &Node, texts: &Variables, role: Role, keys: &MysteryBoxKeys) -> Window {
    let mut root = layout.clone();
    root.set_caption(&role.text(texts, "title"));
    for (node, text) in [("subtitle_text", "subtitle"), ("waiting_text", "waiting"), ("cancel_button", "cancel")] {
        if let Some(node) = root.find_mut(node) {
            node.set_caption(&role.text(texts, text));
        }
    }
    let (reward, needed, color) = match role {
        Role::BoxOwner => (BOX, KEY, tint(&keys.box_color)),
        Role::KeyHolder => (KEY, BOX, tint(&keys.key_color)),
    };
    show_item(&mut root, ["reward_base", "reward_overlay"], reward, color);
    show_item(&mut root, ["needed_base", "needed_overlay"], needed, color);
    modal::window(root)
}

pub fn cancels(path: &[String]) -> bool {
    path.iter().any(|name| name == "header_button_close" || name == "cancel_button")
}
