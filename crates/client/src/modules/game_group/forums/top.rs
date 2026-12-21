use proto::messages::ForumData;
use ui::layout::Node;
use ui::skin::State;

use super::rows::{GROUP_ICON, set_caption, set_visible};
use crate::host::Ctx;
use crate::imaging::group_badge;

const TOP: &str = "top_part";
const HEADER_ICON: &str = "header_icon";
const CLICK_AREA: &str = "top_click_area";
const STATIC_BITMAP: &str = "static_bitmap";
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct Badge {
    node: String,
    code: String,
    key: Option<String>,
}

#[derive(Debug, Default)]
pub struct Badges(Vec<Badge>);

impl Badges {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn show(&mut self, node: String, code: &str) {
        self.0.retain(|badge| badge.node != node);
        self.0.push(Badge { node, code: code.to_owned(), key: None });
    }

    pub fn load(&mut self, ctx: &mut Ctx, root: &mut Node) {
        for badge in &mut self.0 {
            let loaded = badge.key.as_ref().is_some_and(|key| ctx.state.assets.peek_image(key).is_some());
            if loaded {
                continue;
            }
            group_badge::ensure(ctx, &badge.code);
            let key = ctx.state.social.group_badge_assets.get(&badge.code);
            if badge.key.as_ref() == key {
                continue;
            }
            badge.key = key.cloned();
            if let (Some(node), Some(key)) = (root.find_mut(&badge.node), key) {
                node.kind = STATIC_BITMAP.into();
                node.vars.insert(ASSET.into(), key.as_str().into());
                for axis in ["stretched_x", "stretched_y"] {
                    node.vars.insert(axis.into(), "false".into());
                }
            }
        }
    }
}
