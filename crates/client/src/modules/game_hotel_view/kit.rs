use assets::gamedata::Variables;
use assets::products::Products;
use ui::layout::Node;
use ui::window::Window;

use super::config::{CommonSettings, LandingConfig};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::content::layouts::LandingLayouts;

const COLORABLE: &str = "COLORABLE";
const ACTION_PREFIX: &str = "landing_action_";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Catalog(String),
    WebLink(String),
    ClientLink(String),
    Credits,
    PromotedRoom(String),
    RequestBadge(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    TimingCode(String),
    SecondsUntil(String),
    BonusRare,
}

#[derive(Debug, Default)]
pub struct Actions {
    entries: Vec<(Box<str>, Action)>,
}

impl Actions {
    pub fn register(&mut self, action: Action) -> Box<str> {
        let name: Box<str> = format!("{ACTION_PREFIX}{}", self.entries.len()).into();
        self.entries.push((name.clone(), action));
        name
    }

    pub fn find(&self, path: &[String]) -> Option<&Action> {
        path.iter().rev().find_map(|name| self.entries.iter().find(|(n, _)| **n == **name).map(|(_, a)| a))
    }
}

pub struct Env<'a> {
    pub ui: &'a UiContent,
    pub variables: &'a Variables,
    pub texts: &'a Variables,
    pub products: &'a Products,
    pub text: &'a mut TextCache,
    pub now: f64,
}

pub struct Kit<'a> {
    pub ui: &'a UiContent,
    pub variables: &'a Variables,
    pub texts: &'a Variables,
    pub products: &'a Products,
    pub text: &'a mut TextCache,
    pub now: f64,
    pub config: &'a LandingConfig,
    pub actions: &'a mut Actions,
}

impl<'a> Kit<'a> {
    pub fn new(env: Env<'a>, config: &'a LandingConfig, actions: &'a mut Actions) -> Self {
        Self { ui: env.ui, variables: env.variables, texts: env.texts, products: env.products, text: env.text, now: env.now, config, actions }
    }

    pub fn layouts(&self) -> &LandingLayouts {
        &self.ui.landing
    }

    pub fn localize(&self, key: &str) -> String {
        self.texts.get(key).unwrap_or_default()
    }

    pub fn autosize(&mut self, node: Node) -> Node {
        let mut window = Window::new(node);
        crate::windows::autosize(&mut window, self.ui, self.text);
        window.root
    }
}

pub fn colorize(node: &mut Node, common: &CommonSettings) {
    if node.has_tag(COLORABLE) {
        if let Some(color) = common.text_color() {
            node.vars.insert("text_color".into(), format!("0x{color:08x}").into());
        }
        if let Some(color) = common.etching_color() {
            node.vars.insert("etching_color".into(), format!("0x{color:08x}").into());
        }
        if let Some(position) = common.etching_position() {
            node.vars.insert("etching_position".into(), position.into());
        }
    }
    for child in &mut node.children {
        colorize(child, common);
    }
}

pub fn accommodate(node: &mut Node) {
    let (mut left, mut top, mut right, mut bottom, mut changed) = (0, 0, 0, 0, false);
    for c in node.children.iter().filter(|c| c.visible) {
        let r = c.rect;
        if r.x < left {
            right -= r.x - left;
            left = r.x;
            changed = true;
        }
        if r.x + r.w > right {
            right = r.x + r.w;
            changed = true;
        }
        if r.y < top {
            bottom -= r.y - top;
            top = r.y;
            changed = true;
        }
        if r.y + r.h > bottom {
            bottom = r.y + r.h;
            changed = true;
        }
    }
    if !changed {
        return;
    }
    node.rect.x += left;
    node.rect.y += top;
    node.rect.w = right;
    node.rect.h = bottom;
    for c in &mut node.children {
        c.rect.x -= left;
        c.rect.y -= top;
    }
}

pub fn position_after_and_stretch(node: &mut Node, anchor: &str, stretched: &str) {
    let Some(after) = node.find(anchor).map(|a| a.rect.x + a.rect.w + 5) else { return };
    let Some(target) = node.find_mut(stretched) else { return };
    let old = target.rect.x;
    target.rect.x = after;
    let width = target.rect.w + old - after;
    target.resize(width, target.rect.h);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn child(x: i32, y: i32, w: i32, h: i32) -> Node {
        Node { rect: Rect::new(x, y, w, h), ..Node::default() }
    }

    #[test]
    fn accommodating_wraps_visible_children_from_the_origin() {
        let mut node =
            Node { rect: Rect::new(5, 5, 500, 300), children: vec![child(230, 0, 250, 120), child(50, 0, 160, 210)], ..Node::default() };
        node.children.push(Node { visible: false, ..child(0, 0, 900, 900) });
        accommodate(&mut node);
        assert_eq!(node.rect, Rect::new(5, 5, 480, 210));
    }

    #[test]
    fn actions_resolve_from_the_deepest_named_node() {
        let mut actions = Actions::default();
        let name = actions.register(Action::Catalog("page".into()));
        let path = vec!["root".to_string(), name.to_string(), "_BTN_TEXT".to_string()];
        assert_eq!(actions.find(&path), Some(&Action::Catalog("page".into())));
        assert_eq!(actions.find(&["root".to_string()]), None);
    }

    #[test]
    fn colorable_nodes_take_the_common_settings() {
        let common = CommonSettings { text_color: 0xffffff, etching_color: 0, etching_position: "top".into() };
        let mut node = Node { tags: vec![COLORABLE.into()], ..Node::default() };
        colorize(&mut node, &common);
        assert_eq!(node.var("text_color"), Some("0x00ffffff"));
        assert_eq!(node.var("etching_color"), Some("0x00000000"));
        assert_eq!(node.var("etching_position"), Some("top"));
    }
}
