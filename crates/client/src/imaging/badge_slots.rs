use ui::layout::Node;
use ui::window::Tree;

use super::group_badge::{self, BadgeAsset};
use crate::host::Ctx;

const STATIC_BITMAP: &str = "static_bitmap";
const NAMESPACE: &str = "badge_image:";
const ASSET: &str = "asset_uri";
const AXES: [&str; 2] = ["stretched_x", "stretched_y"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Slot {
    node: String,
    code: String,
    key: Option<String>,
    changed: bool,
}

#[derive(Debug, Default)]
pub struct BadgeSlots(Vec<Slot>);

fn show_image(node: &mut Node, key: &str) {
    if &*node.kind != STATIC_BITMAP {
        node.kind = STATIC_BITMAP.into();
        let settings: Vec<(Box<str>, Box<str>)> =
            node.vars.iter().filter_map(|(name, value)| Some((name.strip_prefix(NAMESPACE)?.into(), value.clone()))).collect();
        node.vars.extend(settings);
        for axis in AXES {
            node.vars.entry(axis.into()).or_insert_with(|| "false".into());
        }
    }
    node.vars.insert(ASSET.into(), key.into());
}

impl BadgeSlots {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn show(&mut self, node: String, code: &str) {
        self.0.retain(|slot| slot.node != node);
        self.0.push(Slot { node, code: code.to_owned(), key: None, changed: true });
    }

    pub fn load(&mut self, ctx: &mut Ctx, root: &mut Tree) {
        for slot in &mut self.0 {
            if std::mem::take(&mut slot.changed)
                && let Some(node) = root.find_mut(&slot.node)
            {
                node.vars.remove(ASSET);
            }
            let loaded = slot.key.as_ref().is_some_and(|key| ctx.state.assets.peek_image(key).is_some());
            if loaded {
                continue;
            }
            group_badge::ensure(ctx, &slot.code);
            let key = ctx.state.social.group_badge_assets.get(&slot.code).map(BadgeAsset::key);
            if slot.key.as_deref() == key {
                continue;
            }
            slot.key = key.map(str::to_owned);
            if let (Some(node), Some(key)) = (root.find_mut(&slot.node), key) {
                show_image(node, key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widgets_become_images_that_keep_their_own_settings() {
        let mut node = Node { kind: "widget".into(), ..Node::default() };
        node.vars.insert("badge_image:pivot_point".into(), "center".into());
        node.vars.insert("badge_image:stretched_x".into(), "true".into());
        show_image(&mut node, "badge_a");
        show_image(&mut node, "badge_b");
        assert_eq!((&*node.kind, node.var(ASSET), node.var("pivot_point")), (STATIC_BITMAP, Some("badge_b"), Some("center")));
        assert_eq!((node.var("stretched_x"), node.var("stretched_y")), (Some("true"), Some("false")));
    }

    #[test]
    fn a_node_shows_one_badge_at_a_time() {
        let mut slots = BadgeSlots::default();
        slots.show("a".into(), "b01");
        slots.show("b".into(), "b02");
        slots.show("a".into(), "b03");
        let shown: Vec<(&str, &str)> = slots.0.iter().map(|slot| (slot.node.as_str(), slot.code.as_str())).collect();
        assert_eq!(shown, [("b", "b02"), ("a", "b03")]);
        slots.clear();
        assert!(slots.is_empty());
    }
}
