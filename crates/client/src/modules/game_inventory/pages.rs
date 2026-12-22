use std::ops::Range;

use ui::layout::Node;

pub const PAGES: &str = "item_grid_pages";
const ITEMS_PER_PAGE: usize = 200;
const MOST_CELLS: usize = 9;
const NEAR_AN_END: usize = MOST_CELLS - 2;
const AROUND_CURRENT: usize = 2;

const PAGE_PREFIX: &str = "page_";
const PREVIOUS: &str = "previous";
const NEXT: &str = "next";
const GAP: &str = "page_gap";
const BOX: &str = "page_box";
const LABEL: &str = "page_label";
const UNAVAILABLE_BLEND: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageClick {
    Previous,
    At(usize),
    Next,
}

impl PageClick {
    pub fn find(path: &[String]) -> Option<Self> {
        path.iter().find_map(|name| match name.strip_prefix(PAGE_PREFIX)? {
            PREVIOUS => Some(Self::Previous),
            NEXT => Some(Self::Next),
            page => page.parse().ok().map(Self::At),
        })
    }

    fn name(self) -> String {
        match self {
            Self::Previous => format!("{PAGE_PREFIX}{PREVIOUS}"),
            Self::At(page) => format!("{PAGE_PREFIX}{page}"),
            Self::Next => format!("{PAGE_PREFIX}{NEXT}"),
        }
    }

    fn label(self) -> String {
        match self {
            Self::Previous => "<".into(),
            Self::At(page) => (page + 1).to_string(),
            Self::Next => ">".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Button(PageClick),
    Gap,
}

struct Paint {
    fill: u32,
    stroke: &'static str,
    text: &'static str,
}

const NORMAL: Paint = Paint { fill: 0xF4F4F4, stroke: "0xffb7b7b7", text: "0x444444" };
const HOVERED: Paint = Paint { fill: 0xD3E8F1, stroke: "0xff418db0", text: "0x235061" };
const CURRENT: Paint = Paint { fill: 0x418DB0, stroke: "0xff235061", text: "0xffffff" };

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
        self.total.div_ceil(ITEMS_PER_PAGE).max(1)
    }

    pub fn turn(&mut self, click: PageClick) -> bool {
        let page = self.target(click).unwrap_or(self.current);
        std::mem::replace(&mut self.current, page) != page
    }

    pub fn rewind(&mut self) {
        self.current = 0;
    }

    pub fn range(&self) -> Range<usize> {
        let start = self.current * ITEMS_PER_PAGE;
        start..(start + ITEMS_PER_PAGE).min(self.total)
    }

    fn target(&self, click: PageClick) -> Option<usize> {
        let page = match click {
            PageClick::Previous => self.current.checked_sub(1)?,
            PageClick::At(page) => page,
            PageClick::Next => self.current + 1,
        };
        (page < self.count()).then_some(page)
    }

    fn cells(&self) -> Vec<Cell> {
        let count = self.count();
        let last = count - 1;
        let (from, to) = if count <= MOST_CELLS {
            (0, last)
        } else if self.current + AROUND_CURRENT < NEAR_AN_END {
            (0, NEAR_AN_END - 1)
        } else if self.current + NEAR_AN_END > last + AROUND_CURRENT {
            (count - NEAR_AN_END, last)
        } else {
            (self.current - AROUND_CURRENT, self.current + AROUND_CURRENT)
        };
        let page = |page| Cell::Button(PageClick::At(page));
        let mut cells = vec![Cell::Button(PageClick::Previous)];
        if from > 0 {
            cells.extend([page(0), Cell::Gap]);
        }
        cells.extend((from..=to).map(page));
        if to < last {
            cells.extend([Cell::Gap, page(last)]);
        }
        cells.push(Cell::Button(PageClick::Next));
        cells
    }

    pub fn fill(&self, list: &mut Node, template: &Node, hovered: Option<PageClick>) {
        list.visible = self.count() > 1;
        list.children.clear();
        if !list.visible {
            return;
        }
        list.children.extend(self.cells().into_iter().map(|cell| {
            let mut node = template.clone();
            let (name, caption) = match cell {
                Cell::Button(click) => (click.name(), click.label()),
                Cell::Gap => (GAP.to_owned(), "...".to_owned()),
            };
            node.name = name.into();
            if let Some(label) = node.find_mut(LABEL) {
                label.caption = caption;
            }
            if cell == Cell::Gap {
                node.params = 0;
                node.children.retain(|part| &*part.name != BOX);
            }
            node
        }));
        self.mark(list, hovered);
    }

    pub fn mark(&self, list: &mut Node, hovered: Option<PageClick>) {
        for node in &mut list.children {
            let Some(click) = PageClick::find(&[node.name.to_string()]) else { continue };
            let available = self.target(click).is_some();
            let paint = if click == PageClick::At(self.current) {
                CURRENT
            } else if available && hovered == Some(click) {
                HOVERED
            } else {
                NORMAL
            };
            for part in &mut node.children {
                part.blend = if available { 1.0 } else { UNAVAILABLE_BLEND };
                if &*part.name == BOX {
                    part.color = Some(paint.fill);
                    part.vars.insert("stroke_color".into(), paint.stroke.into());
                } else {
                    part.vars.insert("text_color".into(), paint.text.into());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(total: usize, current: usize) -> Pages {
        let mut pages = Pages::default();
        pages.set_total(total);
        pages.turn(PageClick::At(current));
        pages
    }

    fn row(pages: &Pages) -> String {
        let text = |cell| match cell {
            Cell::Button(click) => click.label(),
            Cell::Gap => "..".into(),
        };
        pages.cells().into_iter().map(text).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn two_hundred_furni_fit_a_page() {
        let mut pages = pages(450, 0);
        assert_eq!((pages.count(), pages.range()), (3, 0..200));
        assert!(pages.turn(PageClick::At(2)));
        assert!(!pages.turn(PageClick::At(9)));
        assert_eq!(pages.range(), 400..450);
        pages.set_total(400);
        assert_eq!((pages.count(), pages.range()), (2, 200..400), "a full last page is not followed by an empty one");
    }

    #[test]
    fn a_shorter_list_falls_back_to_its_last_page() {
        let mut pages = pages(450, 2);
        pages.set_total(250);
        assert_eq!(pages.range(), 200..250);
        pages.set_total(0);
        assert_eq!((pages.count(), pages.range()), (1, 0..0));
    }

    #[test]
    fn the_arrows_turn_one_page_and_stop_at_the_ends() {
        let mut pages = pages(450, 0);
        assert!(!pages.turn(PageClick::Previous));
        assert!(pages.turn(PageClick::Next));
        assert!(pages.turn(PageClick::Next));
        assert!(!pages.turn(PageClick::Next));
        assert_eq!(pages.range(), 400..450);
    }

    #[test]
    fn many_pages_keep_the_ends_and_the_ones_around_the_current() {
        assert_eq!(row(&pages(1800, 8)), "< 1 2 3 4 5 6 7 8 9 >");
        assert_eq!(row(&pages(4000, 4)), "< 1 2 3 4 5 6 7 .. 20 >");
        assert_eq!(row(&pages(4000, 5)), "< 1 .. 4 5 6 7 8 .. 20 >");
        assert_eq!(row(&pages(4000, 14)), "< 1 .. 13 14 15 16 17 .. 20 >");
        assert_eq!(row(&pages(4000, 15)), "< 1 .. 14 15 16 17 18 19 20 >");
        assert_eq!(row(&pages(4000, 19)), "< 1 .. 14 15 16 17 18 19 20 >");
    }

    #[test]
    fn the_page_list_only_shows_with_several_pages() {
        let part = |name: &str| Node { name: name.into(), ..Node::default() };
        let template = Node { children: vec![part(BOX), part(LABEL)], ..Node::default() };
        let mut list = Node::default();
        pages(10, 0).fill(&mut list, &template, None);
        assert!(!list.visible);
        let pages = pages(201, 1);
        pages.fill(&mut list, &template, None);
        let labels: Vec<_> = list.children.iter().map(|c| (&*c.name, c.children[1].caption.as_str(), c.children[0].color)).collect();
        assert!(list.visible);
        assert_eq!(
            labels,
            [
                ("page_previous", "<", Some(NORMAL.fill)),
                ("page_0", "1", Some(NORMAL.fill)),
                ("page_1", "2", Some(CURRENT.fill)),
                ("page_next", ">", Some(NORMAL.fill)),
            ]
        );
        assert_eq!(list.children[3].children[0].blend, UNAVAILABLE_BLEND, "there is no page after the last one");
        list.children[1].rect.x = 9;
        pages.mark(&mut list, Some(PageClick::At(0)));
        assert_eq!(list.children[1].rect.x, 9, "hovering keeps the pages in place");
        assert_eq!(list.children[1].children[0].color, Some(HOVERED.fill));
    }
}
