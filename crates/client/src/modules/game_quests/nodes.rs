use ui::layout::Node;
use ui::skin::Rect;

use super::locale::Locale;

const ASSET_URI: &str = "asset_uri";
const HTML: &str = "html";
const PLAIN_HTML: &str = "formatted_text";
const ITEMLIST_TAG: &str = "_ITEMLIST";

pub fn show(root: &mut Node, name: &str, visible: bool) {
    if let Some(n) = root.find_mut(name) {
        n.visible = visible;
    }
}

pub fn visible(root: &Node, name: &str) -> bool {
    root.find(name).is_some_and(|n| n.visible)
}

pub fn caption(root: &mut Node, name: &str, text: &str) {
    if let Some(n) = root.find_mut(name) {
        n.set_caption(text);
    }
}

pub fn asset(root: &mut Node, name: &str, uri: &str) {
    if let Some(n) = root.find_mut(name) {
        n.vars.insert(ASSET_URI.into(), uri.into());
    }
}

pub fn text_color(root: &mut Node, name: &str, argb: u32) {
    if let Some(n) = root.find_mut(name) {
        n.vars.insert("text_color".into(), format!("{:#x}", argb & 0xFF_FFFF).into());
    }
}

pub fn paint(node: &mut Node, argb: u32) {
    node.color = Some(argb & 0xFF_FFFF);
    node.alpha = (argb >> 24) as u8;
}

pub fn color(root: &mut Node, name: &str, argb: u32) {
    if let Some(n) = root.find_mut(name) {
        paint(n, argb);
    }
}

pub fn rect(root: &Node, name: &str) -> Option<Rect> {
    root.find(name).map(|n| n.rect)
}

pub fn with<T>(root: &mut Node, name: &str, f: impl FnOnce(&mut Node) -> T) -> Option<T> {
    root.find_mut(name).map(f)
}

pub fn prepare(node: &mut Node, locale: &Locale) {
    if let Some(uri) = node.var(ASSET_URI).filter(|u| u.contains("${")) {
        let expanded = locale.expand(uri);
        node.vars.insert(ASSET_URI.into(), expanded.into());
    }
    if &*node.kind == HTML {
        node.kind = PLAIN_HTML.into();
    }
    for child in &mut node.children {
        prepare(child, locale);
    }
}

pub fn make_viewport(root: &mut Node, name: &str) {
    if let Some(n) = root.find_mut(name)
        && !n.has_tag(ITEMLIST_TAG)
    {
        n.tags.push(ITEMLIST_TAG.into());
    }
}

pub fn center(size: (i32, i32), screen: (u32, u32)) -> (i32, i32) {
    ((screen.0 as i32 - size.0) / 2, (screen.1 as i32 - size.1) / 2)
}
