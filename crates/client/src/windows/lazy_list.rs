use std::ops::Range;

use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

const BUFFER: usize = 8;

#[derive(Debug, Default)]
pub struct LazyList {
    tops: Vec<i32>,
    height: i32,
    built: Option<Range<usize>>,
}

fn gap(height: i32) -> Node {
    Node { rect: Rect::new(0, 0, 0, height), params: PARENT_CONTEXT, ..Node::default() }
}

impl LazyList {
    pub fn set_heights(&mut self, heights: impl IntoIterator<Item = i32>) {
        self.tops.clear();
        self.height = 0;
        for height in heights {
            self.tops.push(self.height);
            self.height += height;
        }
        self.built = None;
    }

    pub fn invalidate(&mut self) {
        self.built = None;
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn top(&self, row: usize) -> Option<i32> {
        self.tops.get(row).copied()
    }

    fn row_top(&self, row: usize) -> i32 {
        self.top(row).unwrap_or(self.height)
    }

    fn visible(&self, scroll: i32, height: i32) -> Range<usize> {
        let first = self.tops.partition_point(|top| *top <= scroll).saturating_sub(1);
        first..self.tops.partition_point(|top| *top < scroll + height).max(first)
    }

    pub fn refresh(&mut self, list: &mut Node, mut row: impl FnMut(usize, i32) -> Node) -> bool {
        list.scroll = list.scroll.clamp(0, (self.height - list.rect.h).max(0));
        let visible = self.visible(list.scroll, list.rect.h);
        if self.built.as_ref().is_some_and(|built| built.start <= visible.start && visible.end <= built.end) {
            return false;
        }
        let rows = visible.start.saturating_sub(BUFFER)..(visible.end + BUFFER).min(self.tops.len());
        let (above, below) = (self.row_top(rows.start), self.height - self.row_top(rows.end));
        list.children.clear();
        list.children.push(gap(above));
        list.children.extend(rows.clone().map(|index| row(index, self.row_top(index + 1) - self.row_top(index))));
        list.children.push(gap(below));
        self.built = Some(rows);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(height: i32) -> Node {
        Node { kind: "itemlist_vertical".into(), rect: Rect::new(0, 0, 100, height), ..Node::default() }
    }

    fn total(list: &Node) -> i32 {
        list.children.iter().map(|child| child.rect.h).sum()
    }

    #[test]
    fn only_the_rows_around_the_visible_ones_are_built() {
        let mut rows = LazyList::default();
        rows.set_heights(std::iter::repeat_n(10, 1000));
        let mut list = list(50);
        let row =
            |index: usize, height: i32| Node { name: format!("row_{index}").into(), rect: Rect::new(0, 0, 100, height), ..Node::default() };
        assert!(rows.refresh(&mut list, row));
        assert_eq!((list.children.len(), total(&list)), (2 + 5 + BUFFER, 10_000));
        list.scroll = 20;
        assert!(!rows.refresh(&mut list, row));
        list.scroll = 5000;
        assert!(rows.refresh(&mut list, row));
        assert_eq!((list.children.len(), total(&list)), (2 + 5 + 2 * BUFFER, 10_000));
        assert_eq!(&*list.children[1].name, format!("row_{}", 500 - BUFFER));
        list.scroll = 99_999;
        rows.refresh(&mut list, row);
        assert_eq!((list.scroll, total(&list)), (9950, 10_000));
    }

    #[test]
    fn rows_of_different_heights_keep_their_places() {
        let mut rows = LazyList::default();
        rows.set_heights([10, 30, 5]);
        assert_eq!((rows.top(1), rows.top(2), rows.top(3), rows.height()), (Some(10), Some(40), None, 45));
        assert_eq!((rows.visible(0, 10), rows.visible(39, 2), rows.visible(40, 5)), (0..1, 1..3, 2..3));
        rows.set_heights([]);
        let mut empty = list(50);
        assert!(rows.refresh(&mut empty, |_, _| Node::default()));
        assert_eq!(total(&empty), 0);
    }
}
