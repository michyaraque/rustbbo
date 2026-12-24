use render::{Clip, Quad};
use ui::html::StyleSheet;
use ui::layout::Node;
use ui::paint::Align;
use ui::skin::Rect;
use ui::window::Window;

use super::rich_html::{RichText, link_style};
use crate::content::UiContent;
use crate::engine::text::TextCache;

const EVENT_PREFIX: &str = "event:";
const AUTO_SIZE: &str = "auto_size";
const HTML: &str = "html";

struct Entry {
    name: &'static str,
    text: RichText,
}

#[derive(Default)]
pub struct HtmlTexts {
    entries: Vec<Entry>,
    quads: render::DrawList,
}

fn truthy(node: &Node, key: &str) -> bool {
    node.var(key) == Some("true")
}

impl HtmlTexts {
    pub fn set(&mut self, window: &mut Window, ui: &UiContent, cache: &mut TextCache, name: &'static str, html: &str) {
        self.set_with_links(window, ui, cache, (name, html), &link_style());
    }

    pub fn set_with_links(
        &mut self,
        window: &mut Window,
        ui: &UiContent,
        cache: &mut TextCache,
        (name, html): (&'static str, &str),
        links: &StyleSheet,
    ) {
        self.entries.retain(|e| e.name != name);
        let Some(node) = window.node_mut(name) else { return };
        let width = truthy(node, "word_wrap").then_some(f64::from(node.rect.w));
        let links = (&*node.kind == HTML).then_some(links);
        let align = ui::paint::text_spec(node, &ui.theme.text).align;
        let text = RichText::new(ui, cache, node, html, links, width).aligned(align, node.rect.w);
        node.caption.clear();
        if node.vars.remove(AUTO_SIZE).is_some() {
            node.rect.h = text.height();
        }
        self.entries.push(Entry { name, text });
    }

    pub fn quads(&mut self, window: &Window, cache: &mut TextCache) -> &[Quad] {
        self.quads_after(&[], window, cache)
    }

    pub fn quads_after(&mut self, others: &[Quad], window: &Window, cache: &mut TextCache) -> &[Quad] {
        self.quads.clear();
        self.quads.quads.extend_from_slice(others);
        for entry in &self.entries {
            let Some((area, seen)) = shown(&window.root, window.origin, None, entry.name) else { continue };
            let start = self.quads.quads.len();
            entry.text.draw(cache, &mut self.quads, area.x, area.y);
            let clip = Clip::Rect { x: seen.x as f32, y: seen.y as f32, w: seen.w as f32, h: seen.h as f32 };
            for quad in &mut self.quads.quads[start..] {
                quad.clip = clip;
            }
        }
        &self.quads.quads
    }

    pub fn link_at(&self, window: &Window, x: i32, y: i32) -> Option<String> {
        self.entries.iter().find_map(|entry| {
            let (area, _) = shown(&window.root, window.origin, None, entry.name).filter(|(_, seen)| seen.contains(x, y))?;
            let link = entry.text.link_at(x - area.x, y - area.y)?;
            Some(link.strip_prefix(EVENT_PREFIX).unwrap_or(link).to_string())
        })
    }
}

pub(super) fn shown(node: &Node, origin: (i32, i32), outer: Option<Rect>, name: &str) -> Option<(Rect, Rect)> {
    if !node.visible {
        return None;
    }
    let area = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let seen = outer.map_or(area, |outer| outer.intersect(area));
    if &*node.name == name {
        return Some((area, seen));
    }
    let inner = if node.clipping { Some(seen) } else { outer };
    node.children.iter().find_map(|child| shown(child, (area.x, area.y), inner, name))
}

pub(super) fn line_shift(align: Align, inner: f64, width: f64) -> f64 {
    match align {
        Align::Left => 0.0,
        Align::Center => ((inner - width) / 2.0).floor().max(0.0),
        Align::Right => (inner - width).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_shift_by_whole_pixels_when_centred() {
        assert_eq!(line_shift(Align::Left, 100.0, 40.0), 0.0);
        assert_eq!(line_shift(Align::Center, 101.0, 40.0), 30.0);
        assert_eq!(line_shift(Align::Right, 100.0, 40.0), 60.0);
        assert_eq!(line_shift(Align::Center, 10.0, 40.0), 0.0);
    }

    #[test]
    fn texts_inside_hidden_parents_are_not_shown() {
        let text = Node { name: "text".into(), rect: Rect::new(4, -10, 50, 60), ..Node::default() };
        let mut root = Node { children: vec![text], rect: Rect::new(0, 0, 40, 30), ..Node::default() };
        let (area, seen) = shown(&root, (100, 200), None, "text").unwrap();
        assert_eq!((area, seen), (Rect::new(104, 190, 50, 60), Rect::new(104, 200, 36, 30)));
        root.visible = false;
        assert_eq!(shown(&root, (0, 0), None, "text"), None);
    }
}
