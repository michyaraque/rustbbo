use std::ops::Range;

use ui::layout::Node;

pub const PAGES: &str = "item_grid_pages";
pub const PAGE_PREFIX: &str = "page_";
const PAGE_TAG: &str = "PAGE";
const ITEMS_PER_PAGE: usize = 200;
const CURRENT_COLOR: &str = "0xff0000";
const NORMAL_COLOR: &str = "0x000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pages {
    current: usize,
    total: usize,
}

impl Pages {
    pub fn set_total(&mut self, total: usize) {
        self.total = total;
        self.current = self.current.min(self.count() - 1);
    }

    pub fn count(&self) -> usize {
        self.total / ITEMS_PER_PAGE + 1
    }

    pub fn show(&mut self, page: usize) -> bool {
        let page = page.min(self.count() - 1);
        std::mem::replace(&mut self.current, page) != page
    }

    pub fn range(&self) -> Range<usize> {
        let start = self.current * ITEMS_PER_PAGE;
        start..(start + ITEMS_PER_PAGE).min(self.total)
    }

    pub fn fill(&self, list: &mut Node, template: &Node, hovered: Option<usize>) {
        list.visible = self.count() > 1;
        list.children = (0..self.count())
            .map(|page| {
                let mut node = template.clone();
                node.name = format!("{PAGE_PREFIX}{page}").into();
                if let Some(label) = node.find_tag_mut(PAGE_TAG) {
                    label.caption = page.to_string();
                }
                node
            })
            .collect();
        self.mark(list, hovered);
    }

    pub fn mark(&self, list: &mut Node, hovered: Option<usize>) {
        for (page, node) in list.children.iter_mut().enumerate() {
            let Some(label) = node.find_tag_mut(PAGE_TAG) else { continue };
            let current = page == self.current;
            label.vars.insert("underline".into(), if current { "true" } else { "false" }.into());
            let marked = current || hovered == Some(page);
            label.vars.insert("text_color".into(), if marked { CURRENT_COLOR } else { NORMAL_COLOR }.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_hundred_furni_fit_a_page() {
        let mut pages = Pages::default();
        pages.set_total(450);
        assert_eq!((pages.count(), pages.range()), (3, 0..200));
        assert!(pages.show(2));
        assert!(!pages.show(9));
        assert_eq!(pages.range(), 400..450);
    }

    #[test]
    fn a_shorter_list_falls_back_to_its_last_page() {
        let mut pages = Pages::default();
        pages.set_total(450);
        pages.show(2);
        pages.set_total(250);
        assert_eq!(pages.range(), 200..250);
        pages.set_total(0);
        assert_eq!((pages.count(), pages.range()), (1, 0..0));
    }

    #[test]
    fn the_page_list_only_shows_with_several_pages() {
        let template = Node { children: vec![Node { tags: vec![PAGE_TAG.into()], ..Node::default() }], ..Node::default() };
        let mut list = Node::default();
        let mut pages = Pages::default();
        pages.set_total(10);
        pages.fill(&mut list, &template, None);
        assert!(!list.visible);
        pages.set_total(201);
        pages.show(1);
        pages.fill(&mut list, &template, None);
        let labels: Vec<_> =
            list.children.iter().map(|c| (&*c.name, c.children[0].caption.as_str(), c.children[0].var("underline"))).collect();
        assert!(list.visible);
        assert_eq!(labels, [("page_0", "0", Some("false")), ("page_1", "1", Some("true"))]);
        list.children[0].rect.x = 9;
        pages.mark(&mut list, Some(0));
        assert_eq!(list.children[0].rect.x, 9, "hovering keeps the pages in place");
        assert_eq!(list.children[0].children[0].var("text_color"), Some(CURRENT_COLOR));
    }
}
