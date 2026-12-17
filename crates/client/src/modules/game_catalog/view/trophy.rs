use super::{CatalogView, set_var};

pub const INSCRIPTION: &str = "input_text";
pub const TEASER: &str = "ctlg_teaserimg_1";
const CELL_BACKGROUND: u32 = 0xFFFFFF;
const CELL_ASSETS: [(&str, &str); 3] = [("border", "ctlg_clr_40x32_1"), ("color", "ctlg_clr_40x32_2"), ("chosen", "ctlg_clr_40x32_3")];

impl CatalogView {
    pub fn set_colours(&mut self, colours: &[u32], selected: usize) {
        let cells = colours
            .iter()
            .enumerate()
            .map(|(i, &colour)| {
                let mut cell = self.templates.colour_cell.clone();
                cell.name = format!("colour_{i}").into();
                cell.background = true;
                cell.color = Some(CELL_BACKGROUND);
                for (name, asset) in CELL_ASSETS {
                    if let Some(n) = cell.find_mut(name) {
                        set_var(n, "asset_uri", asset);
                    }
                }
                if let Some(n) = cell.find_mut("color") {
                    n.color = Some(colour);
                }
                if let Some(n) = cell.find_mut("chosen") {
                    n.visible = i == selected;
                }
                cell
            })
            .collect();
        if let Some(grid) = self.window.root.find_mut("colourGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = cells;
        }
        self.window.arrange();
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
