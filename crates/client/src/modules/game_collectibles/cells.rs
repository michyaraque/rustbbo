use render::Quad;
use ui::layout::Node;

use crate::host::State;
use crate::imaging::product_icon::{Catalogue, Product, ProductIcons};
use crate::windows::lazy_grid::LazyGrid;

const GRID: &str = "_ITEMGRID";
const OUTLINE: &str = "border_outline";
const BACKGROUND: &str = "border_background";
const NUMBER: &str = "number";
const NUMBER_BORDER: &str = "text_border";
const CHECKMARK: &str = "checkmark_icon";
const OWNED_NUMBER: u32 = 0x33_7C_00;
const MISSING_NUMBER: u32 = 0x71_8D_AA;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    Missing,
    Owned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Active,
    Hovered,
}

impl Tone {
    pub fn of(hovered: bool, active: bool) -> Self {
        match (hovered, active) {
            (true, _) => Self::Hovered,
            (false, true) => Self::Active,
            (false, false) => Self::Normal,
        }
    }
}

pub fn tint(cell: &mut Node, palette: Palette, tone: Tone) {
    let (background, outline) = match (palette, tone) {
        (Palette::Missing, Tone::Active) => (0xE6_E6_E6, 0xFF_FF_FF),
        (Palette::Missing, Tone::Hovered) => (0xDB_DD_DF, 0xF5_F6_F8),
        (Palette::Missing, Tone::Normal) => (0xC8_CD_D3, 0x8F_9D_B1),
        (Palette::Owned, Tone::Active) => (0xE2_ED_E0, 0xFF_FF_FF),
        (Palette::Owned, Tone::Hovered) => (0xDA_E7_D8, 0xF5_F6_F8),
        (Palette::Owned, Tone::Normal) => (0xD2_E2_CF, 0x86_A1_82),
    };
    super::nodes::colorize(cell, OUTLINE, outline);
    super::nodes::colorize(cell, BACKGROUND, background);
}

fn number_color(owned: bool) -> u32 {
    if owned { OWNED_NUMBER } else { MISSING_NUMBER }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Plain,
    Amount { owned: bool },
    Counted { owned: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub product: Product,
    pub caption: String,
    pub palette: Palette,
    pub mark: Mark,
}

pub struct Cells {
    list: &'static str,
    prefix: &'static str,
    template: Node,
    faces: Vec<Face>,
    grid: LazyGrid,
    icons: ProductIcons,
    hovered: Option<usize>,
    selected: Option<usize>,
}

fn build(template: &Node, prefix: &str, index: usize, face: &Face, tone: Tone, icons: &mut ProductIcons, catalogue: &Catalogue) -> Node {
    let mut cell = template.clone();
    cell.name = format!("{prefix}{index}").into();
    icons.fill_in(&mut cell, &format!("{prefix}{index}:icon"), &face.product, catalogue);
    super::nodes::caption(&mut cell, NUMBER, face.caption.clone());
    match face.mark {
        Mark::Plain => {}
        Mark::Amount { owned } => super::nodes::colorize(&mut cell, NUMBER_BORDER, number_color(owned)),
        Mark::Counted { owned } => {
            super::nodes::colorize(&mut cell, NUMBER_BORDER, number_color(owned));
            super::nodes::show(&mut cell, CHECKMARK, owned);
        }
    }
    tint(&mut cell, face.palette, tone);
    cell
}

impl Cells {
    pub fn new(root: &mut Node, list: &'static str, prefix: &'static str) -> Option<Self> {
        let items = root.find_mut(list)?.find_tag_mut(GRID)?;
        let template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        Some(Self {
            list,
            prefix,
            template,
            faces: Vec::new(),
            grid: LazyGrid::default(),
            icons: ProductIcons::default(),
            hovered: None,
            selected: None,
        })
    }

    pub fn fill(&mut self, faces: Vec<Face>) {
        self.grid.set_cells(faces.len());
        self.faces = faces;
        self.hovered = None;
        self.selected = None;
    }

    pub fn recaption(&mut self, index: usize, caption: String, mark: Mark) {
        if let Some(face) = self.faces.get_mut(index) {
            (face.caption, face.mark) = (caption, mark);
            self.grid.invalidate();
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn index_of(&self, path: &[String]) -> Option<usize> {
        path.iter().find_map(|name| name.strip_prefix(self.prefix)?.parse().ok())
    }

    fn retint(&self, root: &mut Node, index: Option<usize>) {
        let Some((index, face)) = index.and_then(|index| Some((index, self.faces.get(index)?))) else { return };
        if let Some(cell) = root.find_mut(&format!("{}{index}", self.prefix)) {
            tint(cell, face.palette, Tone::of(self.hovered == Some(index), self.selected == Some(index)));
        }
    }

    pub fn hover(&mut self, root: &mut Node, hovered: Option<usize>) {
        if self.hovered != hovered {
            let before = std::mem::replace(&mut self.hovered, hovered);
            self.retint(root, before);
            self.retint(root, hovered);
        }
    }

    pub fn select(&mut self, root: &mut Node, selected: Option<usize>) {
        let before = std::mem::replace(&mut self.selected, selected);
        self.retint(root, before);
        self.retint(root, selected);
    }

    pub fn refresh(&mut self, root: &mut Node, catalogue: &Catalogue) -> bool {
        let Some(items) = root.find_mut(self.list).and_then(|list| list.find_tag_mut(GRID)) else { return false };
        let Self { prefix, template, faces, grid, icons, hovered, selected, .. } = self;
        let cell = (template.rect.w, template.rect.h);
        let mut started = false;
        grid.refresh(items, cell, |index| {
            if !std::mem::replace(&mut started, true) {
                icons.clear();
            }
            let tone = Tone::of(*hovered == Some(index), *selected == Some(index));
            build(template, prefix, index, &faces[index], tone, icons, catalogue)
        })
    }

    pub fn draw(&mut self, state: &mut State) {
        self.icons.draw(state);
    }

    pub fn bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.icons.bitmaps()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_wins_over_the_selection() {
        assert_eq!([Tone::of(true, true), Tone::of(false, true), Tone::of(false, false)], [Tone::Hovered, Tone::Active, Tone::Normal]);
    }

    #[test]
    fn cells_are_tinted_by_what_is_owned() {
        let border = Node { name: BACKGROUND.into(), color: Some(0), ..Node::default() };
        let mut cell = Node { children: vec![Node { name: OUTLINE.into(), children: vec![border], ..Node::default() }], ..Node::default() };
        tint(&mut cell, Palette::Owned, Tone::Normal);
        assert_eq!(cell.find(BACKGROUND).and_then(|node| node.color), Some(13_820_623));
        tint(&mut cell, Palette::Missing, Tone::Hovered);
        assert_eq!(cell.find(BACKGROUND).and_then(|node| node.color), Some(14_409_183));
    }
}
