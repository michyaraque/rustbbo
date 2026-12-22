use crate::content::localization::Params;
use std::sync::Arc;

use assets::gamedata::Gamedata;
use ui::layout::{Node, localize};

const WIDGET: &str = "widget";
const BADGE_NAMESPACE: &str = "badge_image:";

#[derive(Clone)]
pub struct Texts(pub Arc<Gamedata>);

impl Texts {
    pub fn get(&self, key: &str) -> String {
        self.0.texts.get(key).unwrap_or_else(|| key.to_string())
    }

    pub fn with(&self, key: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.get(key), |text, (name, value)| text.fill_param(name, value))
    }

    pub fn localize(&self, text: &str) -> String {
        localize(text, |k| self.0.texts.get(k))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.0.variables.get(key).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
    }
}

pub fn badge_widget(node: &mut Node, asset: Option<&str>) {
    if &*node.kind == WIDGET {
        node.kind = "static_bitmap".into();
        let namespaced: Vec<(Box<str>, Box<str>)> =
            node.vars.iter().filter_map(|(k, v)| k.strip_prefix(BADGE_NAMESPACE).map(|plain| (plain.into(), v.clone()))).collect();
        node.vars.extend(namespaced);
    }
    match asset {
        Some(asset) => {
            node.vars.insert("asset_uri".into(), asset.into());
        }
        None => {
            node.vars.remove("asset_uri");
        }
    }
}

pub fn bitmap_slot(node: &mut Node, name: String) {
    node.kind = "bitmap".into();
    node.name = name.into();
    node.vars.remove("asset_uri");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_widgets_become_bitmaps_with_plain_variables() {
        let mut node = Node { kind: WIDGET.into(), ..Node::default() };
        node.vars.insert("badge_image:zoom_x".into(), "2".into());
        node.vars.insert("badge_image:pivot_point".into(), "center".into());
        badge_widget(&mut node, Some("group_badge:b0101"));
        assert_eq!(&*node.kind, "static_bitmap");
        assert_eq!(
            (node.var("zoom_x"), node.var("pivot_point"), node.var("asset_uri")),
            (Some("2"), Some("center"), Some("group_badge:b0101"))
        );
        badge_widget(&mut node, None);
        assert_eq!(node.var("asset_uri"), None);
    }
}
