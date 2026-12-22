use ui::layout::Node;
use ui::window::Window;

use crate::windows::lazy_list::LazyList;

const SCROLLER: &str = "scroller";
const SCROLLER_WIDTH: i32 = 17;
const STRIPES: [u32; 2] = [0xA2_D6EA, 0xFF_FFFF];
const RESIZE_PAUSE: f64 = 0.3;

pub struct StripedRows {
    list_name: &'static str,
    template: Option<Node>,
    list: LazyList,
    base_width: i32,
    settle_at: Option<f64>,
}

impl StripedRows {
    pub fn new(list_name: &'static str, root: &mut Node) -> Self {
        let mut taken = root.find_mut(list_name).map(|list| std::mem::take(&mut list.children)).unwrap_or_default();
        let template = (!taken.is_empty()).then(|| taken.swap_remove(0));
        Self { list_name, template, list: LazyList::default(), base_width: 0, settle_at: None }
    }

    pub fn show(&mut self, window: &mut Window, count: usize) {
        let height = self.template.as_ref().map_or(0, |row| row.rect.h);
        self.base_width = window.root.find(self.list_name).map_or(0, |list| list.rect.w);
        self.list.set_heights(std::iter::repeat_n(height, count));
        self.fit_scroller(&mut window.root);
    }

    fn fit_scroller(&self, root: &mut Node) {
        let Some(list) = root.find(self.list_name).map(|list| list.rect) else { return };
        let needed = self.list.height() > list.h;
        let Some(scroller) = root.find_mut(SCROLLER).filter(|scroller| scroller.visible != needed) else { return };
        scroller.visible = needed;
        if let Some(node) = root.find_mut(self.list_name) {
            node.resize(if needed { list.w - SCROLLER_WIDTH } else { list.w + SCROLLER_WIDTH }, list.h);
        }
    }

    pub fn follow_size(&mut self, window: &mut Window, now: f64) -> bool {
        if window.take_resize().is_some() && self.settle_at.is_none() {
            self.settle_at = Some(now + RESIZE_PAUSE);
        }
        if self.settle_at.take_if(|at| now >= *at).is_none() {
            return false;
        }
        self.fit_scroller(&mut window.root);
        true
    }

    pub fn prepare(&mut self, root: &mut Node, mut fill: impl FnMut(usize, &mut Node, u32)) -> bool {
        let (Some(template), Some(list)) = (&self.template, root.find_mut(self.list_name)) else { return false };
        let grown = list.rect.w - self.base_width;
        self.list.refresh(list, |index, height| {
            let mut row = template.clone();
            let color = STRIPES[index % STRIPES.len()];
            row.resize(template.rect.w + grown, height);
            row.color = Some(color);
            fill(index, &mut row, color);
            row
        })
    }
}

#[cfg(test)]
mod tests {
    use ui::param::H_STRETCH;
    use ui::skin::Rect;

    use super::*;

    fn window() -> Window {
        let row = Node { rect: Rect::new(0, 0, 263, 14), params: H_STRETCH, ..Node::default() };
        let list = Node { name: "rows".into(), rect: Rect::new(0, 0, 263, 192), children: vec![row], ..Node::default() };
        let scroller = Node { name: SCROLLER.into(), rect: Rect::new(263, 0, 17, 192), ..Node::default() };
        Window::new(Node { children: vec![list, scroller], ..Node::default() })
    }

    #[test]
    fn a_short_list_hides_its_scroll_bar_and_takes_its_place() {
        let mut window = window();
        let mut rows = StripedRows::new("rows", &mut window.root);
        rows.show(&mut window, 3);
        let mut colors = Vec::new();
        assert!(rows.prepare(&mut window.root, |_, row, color| colors.push((row.rect.w, color))));
        assert_eq!(colors, [(280, STRIPES[0]), (280, STRIPES[1]), (280, STRIPES[0])]);
        assert!(!window.root.find(SCROLLER).unwrap().visible);
        rows.show(&mut window, 100);
        assert!(window.root.find(SCROLLER).unwrap().visible);
        assert_eq!(window.root.find("rows").unwrap().rect.w, 263);
    }
}
