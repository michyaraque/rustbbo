use ui::layout::Node;
use ui::window::Window;

use crate::content::StyleFlags;

const NFT_RANGE: std::ops::RangeInclusive<i32> = 1000..=9999;
const STATIC_LIMIT: i32 = 1000;
const MIN_COLUMNS: usize = 4;
const MAX_COLUMNS: usize = 6;
const CELL_SPACING: i32 = 1;
const SINGLE_EXTRA: i32 = 16;
pub const POPUP_OFFSET: i32 = 55;
const FONT_LABELS: [&str; 5] = ["S", "M", "L", "XL", "XXL"];
const HOVER_COLOR: u32 = 0xD0D0D0;
const IDLE_COLOR: u32 = 0xFFFFFF;
const FONT_ACTIVE: &str = "0x333333";
const FONT_IDLE: &str = "0x999999";
const STYLE_PREFIX: &str = "chatstyle_";
const FONT_PREFIX: &str = "fontsize_";

pub struct Viewer<'a> {
    pub employee: bool,
    pub ambassador: bool,
    pub club: bool,
    pub nft: &'a [i32],
    pub purchasable: &'a [i32],
    pub disabled: &'a [i32],
}

pub fn selectable(styles: impl Iterator<Item = (i32, StyleFlags)>, viewer: &Viewer) -> Vec<i32> {
    let mut out = Vec::new();
    for (id, flags) in styles.filter(|(_, f)| !f.system) {
        if NFT_RANGE.contains(&id) {
            if viewer.nft.contains(&id) {
                out.push(id);
            }
            continue;
        }
        if id < STATIC_LIMIT && !flags.purchasable {
            if flags.staff_overrideable && viewer.employee {
                out.push(id);
                continue;
            }
            if flags.ambassador_only && (viewer.employee || viewer.ambassador) {
                out.push(id);
                continue;
            }
            if viewer.disabled.contains(&id) {
                continue;
            }
            if flags.hc_only && viewer.club {
                out.push(id);
                continue;
            }
            if !flags.hc_only && !flags.ambassador_only {
                out.push(id);
                continue;
            }
        }
        if viewer.purchasable.contains(&id) {
            out.push(id);
        }
    }
    out
}

pub fn columns(count: usize) -> usize {
    (count / MAX_COLUMNS + 1).clamp(MIN_COLUMNS, MAX_COLUMNS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Style(i32),
    Font(i32),
}

pub fn classify(path: &[String]) -> Option<Pick> {
    path.iter().find_map(|p| {
        p.strip_prefix(STYLE_PREFIX)
            .and_then(|id| id.parse().ok())
            .map(Pick::Style)
            .or_else(|| p.strip_prefix(FONT_PREFIX).and_then(|i| i.parse().ok()).map(Pick::Font))
    })
}

pub struct StyleSelector {
    pub window: Window,
    pub open: bool,
    hovered: Option<Pick>,
}

pub struct Cells<'a> {
    pub menu: &'a Node,
    pub style: &'a Node,
    pub font: &'a Node,
}

impl StyleSelector {
    pub fn new(cells: Cells, entries: &[(i32, String)]) -> Self {
        let mut root = cells.menu.clone();
        let width = if entries.len() > 1 {
            let columns = columns(entries.len()) as i32;
            (columns - 1) * (cells.style.rect.w + CELL_SPACING) + cells.style.rect.w
        } else {
            cells.style.rect.w + SINGLE_EXTRA
        };
        let styles: Vec<Node> = entries
            .iter()
            .rev()
            .map(|(id, preview)| {
                let mut cell = cells.style.clone();
                cell.name = format!("{STYLE_PREFIX}{id}").into();
                if let Some(bg) = cell.find_mut("background_color") {
                    bg.visible = false;
                }
                if let Some(bitmap) = cell.find_mut("bubble_preview") {
                    bitmap.kind = "static_bitmap".into();
                    bitmap.vars.insert("asset_uri".into(), preview.as_str().into());
                    bitmap.vars.insert("pivot_point".into(), "center".into());
                }
                cell
            })
            .collect();
        let mut grown = 0;
        if let Some(grid) = root.find_mut("itemgrid") {
            grown = width - grid.rect.w;
            grid.rect.w = width;
            grid.children = styles;
        }
        let (width, height) = (root.rect.w + grown, root.rect.h);
        for child in root.children.iter_mut().filter(|c| &*c.name != "itemgrid") {
            child.follow_parent(grown, 0, (width, height));
        }
        root.rect.w += grown;
        root.rect.h = height;
        let fonts: Vec<Node> = FONT_LABELS
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let mut cell = cells.font.clone();
                cell.name = format!("{FONT_PREFIX}{i}").into();
                if let Some(text) = cell.find_mut("label") {
                    text.caption = label.to_string();
                }
                cell
            })
            .collect();
        if let Some(list) = root.find_mut("font_size_list") {
            list.children = fonts;
        }
        let mut window = Window::new(root);
        window.arrange();
        Self { window, open: false, hovered: None }
    }

    pub fn select_style(&mut self, id: i32) {
        let name = format!("{STYLE_PREFIX}{id}");
        if let Some(grid) = self.window.root.find_mut("itemgrid") {
            for cell in &mut grid.children {
                let shown = *cell.name == name;
                if let Some(bg) = cell.find_mut("background_color") {
                    bg.visible = shown;
                }
            }
        }
    }

    pub fn select_font(&mut self, mode: i32) {
        let Some(list) = self.window.root.find_mut("font_size_list") else { return };
        for (i, cell) in list.children.iter_mut().enumerate() {
            let active = i as i32 == mode;
            if let Some(bg) = cell.find_mut("background_color") {
                bg.visible = active;
            }
            if let Some(label) = cell.find_mut("label") {
                label.vars.insert("text_color".into(), if active { FONT_ACTIVE } else { FONT_IDLE }.into());
            }
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let pick = self.window.hit(x, y).and_then(|p| classify(&p));
        if pick == self.hovered {
            return;
        }
        for (target, color) in [(self.hovered, IDLE_COLOR), (pick, HOVER_COLOR)] {
            let name = match target {
                Some(Pick::Style(id)) => format!("{STYLE_PREFIX}{id}"),
                Some(Pick::Font(i)) => format!("{FONT_PREFIX}{i}"),
                None => continue,
            };
            if let Some(bg) = self.window.root.find_mut(&name).and_then(|c| c.find_mut("background_color")) {
                bg.color = Some(color);
            }
        }
        self.hovered = pick;
    }

    pub fn place(&mut self, anchor: ui::skin::Rect) {
        let height = self.window.root.rect.h;
        self.window.origin = (anchor.x - self.window.root.rect.x, anchor.y + anchor.h - POPUP_OFFSET - height - self.window.root.rect.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(system: bool, hc_only: bool, staff: bool, ambassador: bool, purchasable: bool) -> StyleFlags {
        StyleFlags { system, purchasable, hc_only, staff_overrideable: staff, ambassador_only: ambassador }
    }

    #[test]
    fn offered_styles_follow_the_reference_rules() {
        let styles = vec![
            (0, flags(false, false, true, false, false)),
            (1, flags(true, false, false, false, false)),
            (9, flags(false, true, true, false, false)),
            (10, flags(false, false, false, true, false)),
            (11, flags(false, false, false, false, false)),
            (1500, flags(false, false, false, false, false)),
            (20000, flags(false, false, false, false, false)),
        ];
        let viewer = Viewer { employee: false, ambassador: false, club: false, nft: &[1500], purchasable: &[20000], disabled: &[11] };
        assert_eq!(selectable(styles.clone().into_iter(), &viewer), vec![0, 1500, 20000]);
        let club = Viewer { club: true, disabled: &[], ..viewer };
        assert_eq!(selectable(styles.into_iter(), &club), vec![0, 9, 11, 1500, 20000]);
    }

    #[test]
    fn grid_columns_grow_with_the_style_count() {
        assert_eq!((columns(3), columns(24), columns(40)), (4, 5, 6));
        let path = |p: &str| vec!["menu".to_string(), p.to_string()];
        assert_eq!(classify(&path("chatstyle_12")), Some(Pick::Style(12)));
        assert_eq!(classify(&path("fontsize_3")), Some(Pick::Font(3)));
    }
}
