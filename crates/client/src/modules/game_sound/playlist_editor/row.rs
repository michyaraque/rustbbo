use ui::layout::Node;

pub const ASSET: &str = "asset_uri";
pub const DISC_ICON: &str = "jb_icon_disc";
pub const COMPOSER_ICON: &str = "jb_icon_composer";
pub const UNSELECTED: u32 = 0xF1_F1F1;
const BACKGROUND: &str = "background";
const ACTIONS: &str = "action_buttons";
const FRAME: &str = "selected";

pub fn set_picture(node: &mut Node, name: &str, asset: &str) {
    if let Some(picture) = node.find_mut(name) {
        picture.vars.insert(ASSET.into(), asset.into());
    }
}

pub fn fit_picture(node: &mut Node, name: &str, asset: &str, (width, height): (i32, i32)) {
    set_picture(node, name, asset);
    if let Some(picture) = node.find_mut(name) {
        picture.resize_aligned(width, height);
    }
}

pub fn set_text(node: &mut Node, name: &str, text: &str) {
    if let Some(label) = node.find_mut(name) {
        text.clone_into(&mut label.caption);
    }
}

pub fn highlight(row: &mut Node, color: Option<u32>) {
    if let Some(background) = row.find_mut(BACKGROUND) {
        background.color = Some(color.unwrap_or(UNSELECTED));
    }
    for name in [ACTIONS, FRAME] {
        if let Some(part) = row.find_mut(name) {
            part.visible = color.is_some();
        }
    }
}

pub fn index_in(path: &[String], prefix: &str) -> Option<usize> {
    path.iter().find_map(|name| name.strip_prefix(prefix)?.parse().ok())
}
