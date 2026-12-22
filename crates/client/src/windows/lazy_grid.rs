use std::ops::Range;

use ui::arrange::grid_columns;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

const BUFFER_ROWS: usize = 2;
const SPACING: &str = "spacing";

#[derive(Debug, Default)]
pub struct LazyGrid {
    cells: usize,
    built: Option<Range<usize>>,
}

fn gap(width: i32, height: i32) -> Node {
    Node { rect: Rect::new(0, 0, width, height), params: PARENT_CONTEXT, ..Node::default() }
}

impl LazyGrid {
    pub fn set_cells(&mut self, cells: usize) {
        self.cells = cells;
        self.built = None;
    }

    pub fn len(&self) -> usize {
        self.cells
    }

    pub fn is_empty(&self) -> bool {
        self.cells == 0
    }

    pub fn invalidate(&mut self) {
        self.built = None;
    }

    pub fn refresh(&mut self, grid: &mut Node, cell: (i32, i32), mut build: impl FnMut(usize) -> Node) -> bool {
        let spacing = grid.var(SPACING).and_then(|spacing| spacing.parse().ok()).unwrap_or(0);
        let (step, columns) = (cell.1 + spacing, grid_columns(grid.rect.w, cell.0, spacing));
        let rows = self.cells.div_ceil(columns);
        grid.scroll = grid.scroll.clamp(0, (rows as i32 * step - spacing - grid.rect.h).max(0));
        let first = (grid.scroll / step) as usize;
        let last = ((grid.scroll + grid.rect.h).max(0) as usize).div_ceil(step as usize).min(rows).max(first);
        if self.built.as_ref().is_some_and(|built| built.start <= first && last <= built.end) {
            return false;
        }
        let shown = first.saturating_sub(BUFFER_ROWS)..(last + BUFFER_ROWS).min(rows);
        grid.children.clear();
        if shown.start > 0 {
            grid.children.push(gap(grid.rect.w, shown.start as i32 * step - spacing));
        }
        grid.children.extend((shown.start * columns..(shown.end * columns).min(self.cells)).map(&mut build));
        if shown.end < rows {
            grid.children.push(gap(grid.rect.w, (rows - shown.end) as i32 * step - spacing));
        }
        self.built = Some(shown);
        true
    }
}

#[cfg(test)]
mod tests {
    use ui::window::Window;

    use super::*;

    fn grid(height: i32) -> Node {
        Node {
            kind: "itemgrid_vertical".into(),
            name: "grid".into(),
            rect: Rect::new(0, 0, 105, height),
            scrolled: true,
            ..Node::default()
        }
    }

    fn cell(index: usize) -> Node {
        Node { name: format!("cell_{index}").into(), rect: Rect::new(0, 0, 10, 20), ..Node::default() }
    }

    #[test]
    fn only_the_rows_on_screen_are_built_and_keep_their_place() {
        let mut lazy = LazyGrid::default();
        lazy.set_cells(1000);
        let mut node = grid(60);
        assert!(lazy.refresh(&mut node, (10, 20), cell));
        assert_eq!(node.children.len(), (3 + BUFFER_ROWS) * 10 + 1);
        node.scroll = 1000;
        assert!(lazy.refresh(&mut node, (10, 20), cell));
        assert!(!lazy.refresh(&mut node, (10, 20), cell));
        let mut window = Window::new(Node { rect: Rect::new(0, 0, 105, 60), children: vec![node], ..Node::default() });
        window.arrange();
        assert_eq!(window.rect_of("cell_500").map(|at| (at.x, at.y)), Some((0, 0)));
        assert_eq!(window.rect_of("cell_511").map(|at| (at.x, at.y)), Some((10, 20)));
        assert_eq!(window.root.children[0].extent, 2000);
    }

    #[test]
    fn spaced_rows_take_the_same_columns_as_the_arranged_grid() {
        for width in 60..90 {
            let mut lazy = LazyGrid::default();
            lazy.set_cells(400);
            let mut node = grid(60);
            node.rect.w = width;
            node.vars.insert(SPACING.into(), "3".into());
            node.scroll = 230;
            assert!(lazy.refresh(&mut node, (10, 20), cell));
            let mut window = Window::new(Node { rect: Rect::new(0, 0, width, 60), children: vec![node], ..Node::default() });
            window.arrange();
            let columns = grid_columns(width, 10, 3);
            let first = 10 * columns;
            assert_eq!(window.rect_of(&format!("cell_{first}")).map(|at| (at.x, at.y)), Some((0, 0)), "width {width}");
            assert_eq!(window.root.children[0].extent, 400_usize.div_ceil(columns) as i32 * 23 - 3, "width {width}");
        }
    }

    #[test]
    fn a_short_grid_builds_everything_once() {
        let mut lazy = LazyGrid::default();
        lazy.set_cells(3);
        let mut node = grid(60);
        node.scroll = 40;
        assert!(lazy.refresh(&mut node, (10, 20), cell));
        assert_eq!((node.children.len(), node.scroll, lazy.len()), (3, 0, 3));
        lazy.set_cells(0);
        assert!(lazy.refresh(&mut node, (10, 20), cell) && node.children.is_empty() && lazy.is_empty());
    }
}
