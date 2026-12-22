use proto::messages::ForumData;
use ui::layout::Node;
use ui::skin::State;

use super::rows::{GROUP_ICON, set_caption, set_visible};

const TOP: &str = "top_part";
const HEADER_ICON: &str = "header_icon";
const CLICK_AREA: &str = "top_click_area";
const ASSET: &str = "asset_uri";

pub fn show_group(root: &mut Node, forum: &ForumData) {
    let Some(top) = root.find_mut(TOP) else { return };
    set_visible(top, GROUP_ICON, true);
    set_visible(top, HEADER_ICON, false);
    set_caption(top, "top_header_text", &forum.summary.name);
    set_caption(top, "top_text", &forum.summary.description);
    if let Some(area) = top.find_mut(CLICK_AREA) {
        area.state = State::Default;
    }
}

pub fn show_list(root: &mut Node, code: i32, title: &str, description: &str) {
    let Some(top) = root.find_mut(TOP) else { return };
    set_visible(top, GROUP_ICON, false);
    if let Some(icon) = top.find_mut(HEADER_ICON) {
        icon.visible = true;
        icon.vars.insert(ASSET.into(), format!("forum_forum_list{code}").into());
    }
    set_caption(top, "top_header_text", title);
    set_caption(top, "top_text", description);
    if let Some(area) = top.find_mut(CLICK_AREA) {
        area.state = State::Disabled;
    }
}
