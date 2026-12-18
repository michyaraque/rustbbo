use ui::layout::Node;
use ui::skin::Rect;

use super::view::InventoryView;

const LOADING: &str = "loading_container";
const DOWNLOAD: &str = "download_image";
const GRID: &str = "skeleton_grid";
const GAP: i32 = 2;
const HIDDEN: [&str; 3] = ["outline", "number_container", "number"];

fn cells(area: (i32, i32), cell: (i32, i32)) -> Vec<(i32, i32)> {
    let (w, h) = (cell.0.max(1), cell.1.max(1));
    let columns = ((area.0 + GAP) / (w + GAP)).max(1);
    let rows = ((area.1 + GAP) / (h + GAP)).max(1);
    (0..rows).flat_map(|r| (0..columns).map(move |c| (c * (w + GAP), r * (h + GAP)))).collect()
}

impl InventoryView {
    pub fn set_skeleton(&mut self, on: bool) {
        let mut template = self.thumb.clone();
        let Some(loading) = self.window.node_mut(LOADING) else { return };
        let shown = loading.find(GRID).is_some_and(|g| g.visible);
        if shown == on && (loading.find(GRID).is_some() || !on) {
            return;
        }
        if on && loading.find(GRID).is_none() {
            for name in HIDDEN {
                if let Some(n) = template.find_mut(name) {
                    n.visible = false;
                }
            }
            template.set_loading(true);
            let area = (loading.rect.w, loading.rect.h);
            let children = cells(area, (template.rect.w, template.rect.h))
                .into_iter()
                .map(|(x, y)| Node { rect: Rect::new(x, y, template.rect.w, template.rect.h), ..template.clone() })
                .collect();
            loading.children.push(Node { name: GRID.into(), rect: Rect::new(0, 0, area.0, area.1), children, ..Node::default() });
        }
        if let Some(grid) = loading.find_mut(GRID) {
            grid.visible = on;
        }
        if let Some(download) = loading.find_mut(DOWNLOAD) {
            download.visible = !on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_loading_area_with_whole_cells() {
        let at = cells((264, 268), (40, 40));
        assert_eq!(at.len(), 6 * 6);
        assert_eq!(at[1], (42, 0));
        assert_eq!(at[6], (0, 42));
        assert_eq!(cells((10, 10), (40, 40)), [(0, 0)]);
    }
}
