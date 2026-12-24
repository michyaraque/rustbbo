use render::{DrawList, Quad};
use ui::html::StyleSheet;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::Window;

use super::html_texts::shown;
use super::rich_html::{RichText, link_style};
use super::words::{Reader, Said, Surface, reading_of};
use crate::content::UiContent;
use crate::engine::text::TextCache;

const CONTAINER: &str = "container";
const BITMAP: &str = "bitmap";
const FIRST_LABEL: u64 = 1 << 32;
const EVENT: &str = "event:";

struct Label {
    slot: String,
    text: RichText,
    said: Option<Said>,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct HtmlLabels {
    labels: Vec<Label>,
    scratch: DrawList,
}

impl HtmlLabels {
    pub fn clear(&mut self) {
        self.labels.clear();
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.labels.retain(|label| keep(&label.slot));
    }

    pub fn attach(&mut self, node: &mut Node, slot: &str, html: &str, ui: &UiContent, cache: &mut TextCache) {
        self.attach_styled(node, slot, html, None, ui, cache);
    }

    pub fn attach_with_links(&mut self, node: &mut Node, slot: &str, html: &str, ui: &UiContent, cache: &mut TextCache) {
        self.attach_styled(node, slot, html, Some(&link_style()), ui, cache);
    }

    fn attach_styled(&mut self, node: &mut Node, slot: &str, html: &str, links: Option<&StyleSheet>, ui: &UiContent, cache: &mut TextCache) {
        self.retain(|name| name != slot);
        let [left, top, right, bottom] = node.margins;
        let wraps = node.var("word_wrap") == Some("true");
        let width = wraps.then(|| f64::from(node.rect.w - left - right));
        let text = RichText::new(ui, cache, node, html, links, width);
        let size = (text.width(), text.height());
        let inner = node.rect.w - left - right;
        let x = match node.var("auto_size") {
            Some("center") => left + (inner - size.0) / 2,
            Some("right") => left + inner - size.0,
            _ => left,
        };
        let label = Node {
            kind: BITMAP.into(),
            name: slot.into(),
            rect: Rect::new(x, top, size.0, size.1),
            params: PARENT_CONTEXT,
            ..Node::default()
        };
        let said = reading_of(node).map(|(place, author)| Said { place, author, text: text.plain() });
        node.kind = CONTAINER.into();
        node.caption.clear();
        node.children = vec![label];
        let grows = node.var("auto_size").is_some_and(|side| side != "none");
        if grows {
            node.rect.h = size.1 + top + bottom;
        }
        if grows && !wraps && node.var("auto_size") == Some("left") {
            node.rect.w = left + size.0 + right;
        }
        self.labels.push(Label { slot: slot.to_owned(), text, said, quads: Vec::new() });
    }

    pub fn draw(&mut self, window: &Window, cache: &mut TextCache) {
        let bounds = window.bounds();
        for (number, label) in (FIRST_LABEL..).zip(&mut self.labels) {
            label.quads.clear();
            if window.rect_of(&label.slot).is_none_or(|area| area.intersect(bounds).is_empty()) {
                continue;
            }
            self.scratch.clear();
            let place = label.said.as_ref().and_then(|_| shown(&window.root, window.origin, None, &label.slot));
            if let (Some(Said { place, author, text }), Some((area, seen))) = (&label.said, place)
                && let Some(read) = cache.words.find(*place, author, text)
            {
                let surface = Surface::Window(window.id());
                let reader = Reader { surface, text: number, read, seen: Some(seen), offset: (area.x, area.y) };
                label.text.read(cache, &mut self.scratch, 0, 0, &reader);
            }
            label.text.draw(cache, &mut self.scratch, 0, 0);
            label.quads.extend_from_slice(&self.scratch.quads);
        }
    }

    pub fn bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.labels.iter().map(|label| (label.slot.as_str(), label.quads.as_slice()))
    }

    pub fn link_at(&self, window: &Window, x: i32, y: i32) -> Option<String> {
        self.labels.iter().find_map(|label| {
            let area = window.rect_of(&label.slot).filter(|area| area.contains(x, y))?;
            let link = label.text.link_at(x - area.x, y - area.y)?;
            Some(link.strip_prefix(EVENT).unwrap_or(link).to_owned())
        })
    }
}
