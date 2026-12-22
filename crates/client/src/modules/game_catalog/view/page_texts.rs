use render::Quad;
use ui::html::StyleSheet;
use ui::layout::Node;
use ui::window::Window;

use super::localization::page_fields;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::html_texts::HtmlTexts;

const LINK_COLOR: &str = "#333333";

#[derive(Default)]
pub struct PageTexts {
    waiting: Vec<(&'static str, String)>,
    shown: HtmlTexts,
}

fn has_markup(node: &Node) -> bool {
    matches!(&*node.kind, "html" | "formatted_text") && node.caption.contains('<')
}

fn page_links() -> StyleSheet {
    let mut sheet = StyleSheet::default();
    sheet.set("a:link", vec![("textDecoration".into(), "underline".into()), ("color".into(), LINK_COLOR.into())]);
    sheet
}

impl PageTexts {
    pub fn collect(&mut self, page: &Node, code: &str) {
        self.shown = HtmlTexts::default();
        self.waiting.clear();
        for name in page_fields(code) {
            if let Some(node) = page.find(name).filter(|node| has_markup(node)) {
                self.waiting.push((name, node.caption.clone()));
            }
        }
    }

    pub fn typeset(&mut self, window: &mut Window, ui: &UiContent, cache: &mut TextCache) {
        if self.waiting.is_empty() {
            return;
        }
        let links = page_links();
        for (name, html) in self.waiting.drain(..) {
            self.shown.set_with_links(window, ui, cache, (name, &html), &links);
        }
    }

    pub fn quads_after(&mut self, others: &[Quad], window: &Window, cache: &mut TextCache) -> &[Quad] {
        self.shown.quads_after(others, window, cache)
    }

    pub fn link_at(&self, window: &Window, x: i32, y: i32) -> Option<String> {
        self.shown.link_at(window, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_markup_of_rich_elements_is_typeset() {
        let node = |name: &str, kind: &str, caption: &str| Node {
            name: name.into(),
            kind: kind.into(),
            caption: caption.into(),
            ..Node::default()
        };
        let children = vec![
            node("ctlg_description", "formatted_text", "A <font color=\"#ff0000\">red</font> chair"),
            node("ctlg_special_txt", "text", "1 < 2"),
            node("ctlg_text_1", "html", "no markup"),
        ];
        let page = Node { children, ..Node::default() };
        let mut texts = PageTexts::default();
        texts.collect(&page, "default_3x3");
        assert_eq!(texts.waiting.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["ctlg_description"]);
        texts.collect(&Node::default(), "default_3x3");
        assert!(texts.waiting.is_empty());
    }
}
