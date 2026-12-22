use ui::layout::{Layout, Node};
use ui::window::Window;

use crate::modules::game_furni::dialog::Dialog;
use crate::windows::dropdown::DropPopup;

pub const PREVIEWS: [&str; 2] = ["original_preview_image", "recolored_preview_image"];
const PREVIEW_SECTIONS: [&str; 2] = ["original_preview_section", "preview_section"];
const PREVIEW_IMAGE: &str = "preview_image";
const GRIDS: [&str; 2] = ["default_colors", "room_colors"];
const CELL_PREFIXES: [&str; 2] = ["default_color_", "room_color_"];
const GRID_ITEMS: &str = "_ITEMGRID";
const SPACING: &str = "spacing";
const APPLY: &str = "apply";
pub const SCOPE: &str = "scope";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Apply,
    Scope,
    Color(u32),
}

#[derive(Debug, Default)]
struct Palette {
    colors: Vec<u32>,
}

impl Palette {
    fn set(&mut self, colors: &[u32]) {
        self.colors.retain(|color| colors.contains(color));
        for color in colors {
            if !self.colors.contains(color) {
                self.colors.push(*color);
            }
        }
    }
}

fn grid_items<'w>(window: &'w mut Window, grid: &str) -> Option<&'w mut Node> {
    window.node_mut(grid)?.find_tag_mut(GRID_ITEMS)
}

fn cell(template: &Node, prefix: &str, index: usize, color: u32) -> Node {
    let mut cell = template.clone();
    cell.name = format!("{prefix}{index}").into();
    if let Some(swatch) = cell.find_mut("color") {
        swatch.color = Some(color);
    }
    cell
}

pub struct RecolorView {
    pub dialog: Dialog,
    pub popup: Option<DropPopup>,
    pub color: u32,
    template: Node,
    palettes: [Palette; 2],
}

pub fn build(layout: &Layout) -> (Window, Node) {
    let mut window = Window::new(layout.root.clone());
    for (section, name) in PREVIEW_SECTIONS.into_iter().zip(PREVIEWS) {
        if let Some(image) = window.node_at_mut(&[section, PREVIEW_IMAGE]) {
            image.name = name.into();
        }
    }
    for grid in GRIDS {
        let spacing = window.root.find(grid).and_then(|node| node.vars.get(SPACING).cloned());
        if let (Some(items), Some(spacing)) = (grid_items(&mut window, grid), spacing) {
            items.vars.insert(SPACING.into(), spacing);
        }
    }
    let template = grid_items(&mut window, GRIDS[0]).and_then(|items| items.children.pop()).unwrap_or_default();
    (window, template)
}

impl RecolorView {
    pub fn new(dialog: Dialog, template: Node) -> Self {
        Self { dialog, popup: None, color: 0, template, palettes: Default::default() }
    }

    pub fn allows(&self, color: u32) -> bool {
        self.palettes[0].colors.contains(&color)
    }

    pub fn set_palette(&mut self, colors: &[u32]) {
        self.fill(0, colors);
    }

    pub fn set_room_colors(&mut self, colors: &[u32]) {
        self.fill(1, colors);
    }

    fn fill(&mut self, at: usize, colors: &[u32]) {
        self.palettes[at].set(colors);
        let shown = &self.palettes[at].colors;
        let cells = shown.iter().enumerate().map(|(index, color)| cell(&self.template, CELL_PREFIXES[at], index, *color)).collect();
        if let Some(items) = grid_items(&mut self.dialog.window, GRIDS[at]) {
            items.children = cells;
        }
        self.mark();
        self.dialog.window.arrange();
    }

    fn mark(&mut self) {
        for (grid, palette) in GRIDS.into_iter().zip(&self.palettes) {
            let Some(items) = grid_items(&mut self.dialog.window, grid) else { continue };
            for (cell, color) in items.children.iter_mut().zip(&palette.colors) {
                if let Some(selection) = cell.find_mut("selection") {
                    selection.visible = *color == self.color;
                }
            }
        }
    }

    pub fn select(&mut self, color: u32) {
        self.color = color;
        self.mark();
        let allowed = self.allows(color);
        self.dialog.window.enable(APPLY, allowed);
    }

    pub fn reset(&mut self) {
        self.set_scope(0);
        if let Some(items) = grid_items(&mut self.dialog.window, GRIDS[1]) {
            items.scroll = 0;
        }
        self.dialog.window.visible = true;
    }

    pub fn hide(&mut self) {
        self.popup = None;
        self.dialog.window.visible = false;
    }

    pub fn set_scope(&mut self, index: usize) {
        if let Some(menu) = self.dialog.window.node_mut(SCOPE) {
            ui::dropmenu::select(menu, index);
        }
    }

    pub fn scope(&self) -> Option<i32> {
        let menu = self.dialog.window.root.find(SCOPE)?;
        i32::try_from(ui::dropmenu::selection(menu)?).ok()
    }

    pub fn classify(&self, path: &[String]) -> Option<Click> {
        path.iter().rev().find_map(|name| match name.as_str() {
            "header_button_close" => Some(Click::Close),
            APPLY => Some(Click::Apply),
            SCOPE => Some(Click::Scope),
            name => CELL_PREFIXES.into_iter().zip(&self.palettes).find_map(|(prefix, palette)| {
                let index: usize = name.strip_prefix(prefix)?.parse().ok()?;
                palette.colors.get(index).copied().map(Click::Color)
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_keep_the_place_of_the_colours_that_stay() {
        let mut palette = Palette::default();
        palette.set(&[1, 5, 9]);
        palette.set(&[3, 5, 9]);
        assert_eq!(palette.colors, [5, 9, 3]);
        palette.set(&[]);
        assert!(palette.colors.is_empty());
    }
}
