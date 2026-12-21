use render::{Clip, Quad};
use ui::layout::Node;
use ui::paint::Align;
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
        self.entries.retain(|e| e.name != name);
        let Some(node) = window.node_mut(name) else { return };
        let width = truthy(node, "word_wrap").then_some(f64::from(node.rect.w));
        let links = (&*node.kind == HTML).then(link_style);
        let align = ui::paint::text_spec(node, &ui.theme.text).align;
        let text = RichText::new(ui, cache, node, html, links.as_ref(), width).aligned(align, node.rect.w);
        node.caption.clear();
        if node.vars.remove(AUTO_SIZE).is_some() {
            node.rect.h = text.height();
        }
        self.entries.push(Entry { name, text });
    }

    pub fn quads(&mut self, window: &Window, cache: &mut TextCache) -> &[Quad] {
        self.quads.clear();
        for entry in &self.entries {
            let Some(area) = window.rect_of(entry.name).filter(|_| shown(&window.root, entry.name)) else { continue };
            let start = self.quads.quads.len();
            entry.text.draw(cache, &mut self.quads, area.x, area.y);
            let clip = Clip::Rect { x: area.x as f32, y: area.y as f32, w: area.w as f32, h: area.h as f32 };
            for quad in &mut self.quads.quads[start..] {
                quad.clip = clip;
            }
        }
        &self.quads.quads
    }

    pub fn link_at(&self, window: &Window, x: i32, y: i32) -> Option<String> {
        self.entries.iter().find_map(|entry| {
            let area = window.rect_of(entry.name).filter(|r| r.contains(x, y) && shown(&window.root, entry.name))?;
            let link = entry.text.link_at(x - area.x, y - area.y)?;
            Some(link.strip_prefix(EVENT_PREFIX).unwrap_or(link).to_string())
        })
    }
}

fn shown(node: &Node, name: &str) -> bool {
    node.visible && (&*node.name == name || node.children.iter().any(|c| shown(c, name)))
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
        let text = Node { name: "text".into(), ..Node::default() };
        let mut root = Node { children: vec![text], ..Node::default() };
        assert!(shown(&root, "text"));
        root.visible = false;
        assert!(!shown(&root, "text"));
    }
}
