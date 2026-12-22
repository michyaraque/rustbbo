use ui::layout::Node;
use ui::skin::Rect;

use super::{CatalogView, set_var};

pub const INSCRIPTION: &str = "input_text";
pub const TEASER: &str = "ctlg_teaserimg_1";
const CELL_BACKGROUND: u32 = 0xFFFFFF;
const COLOUR_GRID: &str = "colourGrid";
const ITEM_GRID: &str = "_ITEMGRID";
pub const TROPHY_CELLS: Cells = Cells {
    assets: [("border", "ctlg_clr_40x32_1"), ("color", "ctlg_clr_40x32_2"), ("chosen", "ctlg_clr_40x32_3")],
    size: None,
};

#[derive(Debug, Clone, Copy)]
pub struct Cells {
    pub assets: [(&'static str, &'static str); 3],
    pub size: Option<(i32, i32)>,
}

impl CatalogView {
    pub fn set_colours(&mut self, colours: &[u32], selected: usize) {
        self.set_colour_cells(colours, Some(selected), TROPHY_CELLS);
    }

    pub fn set_colour_cells(&mut self, colours: &[u32], selected: Option<usize>, cells: Cells) {
        let cells = colours
            .iter()
            .enumerate()
            .map(|(i, &colour)| {
                let mut cell = self.templates.colour_cell.clone();
                cell.name = format!("colour_{i}").into();
                cell.background = true;
                cell.color = Some(CELL_BACKGROUND);
                if let Some((w, h)) = cells.size {
                    cell.resize(w, h);
                }
                for (name, asset) in cells.assets {
                    if let Some(n) = cell.find_mut(name) {
                        set_var(n, "asset_uri", asset);
                    }
                }
                if let Some(n) = cell.find_mut("color") {
                    n.color = Some(colour);
                }
                if let Some(n) = cell.find_mut("chosen") {
                    n.visible = Some(i) == selected;
                }
                cell
            })
            .collect();
        if let Some(grid) = self.window.root.find_mut(COLOUR_GRID) {
            let target = if grid.find_tag(ITEM_GRID).is_some() { grid.find_tag_mut(ITEM_GRID) } else { Some(grid) };
            if let Some(target) = target {
                target.children = cells;
            }
        }
        self.window.arrange();
    }

    pub fn set_colour_pairs(&mut self, colours: &[(u32, u32)], selected: Option<usize>, cells: Cells) {
        let primary: Vec<u32> = colours.iter().map(|(primary, _)| *primary).collect();
        self.set_colour_cells(&primary, selected, cells);
        let Some(grid) = self.window.root.find_mut(COLOUR_GRID) else { return };
        for (index, (primary, secondary)) in colours.iter().enumerate().filter(|(_, (primary, secondary))| primary != secondary) {
            let Some(cell) = grid.find_mut(&format!("colour_{index}")) else { continue };
            let Some(at) = cell.children.iter().position(|child| &*child.name == "color") else { continue };
            let mut half = Node { color: Some(*secondary), name: "".into(), ..cell.children[at].clone() };
            let (rect, left) = (half.rect, half.rect.w / 2);
            (half.rect.x, half.rect.y) = (-left, 0);
            let right = Rect::new(rect.x + left, rect.y, rect.w - left, rect.h);
            cell.children.insert(at + 1, Node { rect: right, params: half.params, children: vec![half], ..Node::default() });
            cell.children[at].color = Some(*primary);
        }
    }

    pub fn set_models(&mut self, many: bool) {
        for name in ["ctlg_prevmodel_button", "ctlg_nextmodel_button"] {
            self.window.show(name, many);
        }
    }

    pub fn clear_teaser(&mut self) {
        if let Some(n) = self.window.node_mut(TEASER) {
            n.vars.remove("asset_uri");
        }
    }

    pub fn set_inscription(&mut self, text: &str, focused: bool) {
        if let Some(input) = self.window.node_mut(INSCRIPTION) {
            input.caption = text.to_string();
            set_var(input, "caret", if focused { "true" } else { "false" });
        }
    }
}
