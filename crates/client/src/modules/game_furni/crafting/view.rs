use std::ops::Range;

use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::window::{Frame, Window};

use super::info::CraftButton;
use crate::host::{Event, State};
use crate::windows::modal;

const VIEW: &str = "craftingwidget";
const GRID_ITEMS: &str = "_ITEMGRID";
const SPACING: &str = "spacing";
const BITMAP: &str = "bitmap";
const TOOL_TIP: &str = "tooltip";
const NUMBER: &str = "number";
const NUMBER_CONTAINER: &str = "number_container";
const TITLE: &str = "header_mixer";
const TEXTS: [&str; 2] = ["info_text1", "info_text2"];
const CRAFT: &str = "btn_craft";
const CRAFT_TEXT: &str = "crafting.btn.craft";
const NOT_OWNER_TEXT: &str = "crafting.btn.notowner";
const PROGRESS: &str = "progress_bar";
const CANCEL: &str = "btn_cancel";
const BAR: &str = "bar";
const WHEEL_STEP: i32 = 21;
pub const INFO_ICON: &str = "furniture_icon";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    Recipes,
    Stock,
    Mixer,
}

impl Grid {
    pub const ALL: [Self; 3] = [Self::Recipes, Self::Stock, Self::Mixer];

    fn node(self) -> &'static str {
        match self {
            Self::Recipes => "itemgrid_products",
            Self::Stock => "itemgrid_inventory",
            Self::Mixer => "itemgrid_mixer",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Recipes => "recipe",
            Self::Stock => "stock",
            Self::Mixer => "mixed",
        }
    }

    fn cell(self, index: usize) -> String {
        format!("{}_{index}", self.prefix())
    }

    pub fn icon(self, index: usize) -> String {
        format!("{}_icon_{index}", self.prefix())
    }

    fn index(self, name: &str) -> Option<usize> {
        name.strip_prefix(self.prefix())?.strip_prefix('_')?.parse().ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Cell(Grid, usize),
    Craft,
    Cancel,
}

fn classify(path: &[String]) -> Option<Press> {
    path.iter().rev().find_map(|name| match name.as_str() {
        CRAFT => Some(Press::Craft),
        PROGRESS => Some(Press::Cancel),
        name => Grid::ALL.into_iter().find_map(|grid| grid.index(name).map(|index| Press::Cell(grid, index))),
    })
}

pub struct Cell<'a> {
    pub name: &'a str,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crafter {
    Owner,
    Visitor,
}

pub struct CraftingView {
    pub window: Window,
    template: Node,
    screen: (i32, i32),
    grab: Option<(i32, i32)>,
}

fn items_mut(window: &mut Window, grid: Grid) -> Option<&mut Node> {
    let node = window.node_mut(grid.node())?;
    if node.find_tag(GRID_ITEMS).is_some() { node.find_tag_mut(GRID_ITEMS) } else { Some(node) }
}

fn items(window: &Window, grid: Grid) -> Option<&Node> {
    let node = window.root.find(grid.node())?;
    node.find_tag(GRID_ITEMS).or(Some(node))
}

fn build(template: &Node, grid: Grid, index: usize, cell: &Cell) -> Node {
    let mut node = template.clone();
    node.name = grid.cell(index).into();
    if let Some(bitmap) = node.find_mut(BITMAP) {
        bitmap.name = grid.icon(index).into();
    }
    if let Some(tip) = node.find_mut(TOOL_TIP) {
        tip.vars.insert(TOOL_TIP_CAPTION.into(), cell.name.into());
    }
    if let Some(container) = node.find_mut(NUMBER_CONTAINER) {
        container.visible = cell.count > 0;
        if let Some(number) = container.find_mut(NUMBER).filter(|_| cell.count > 0) {
            number.caption = cell.count.to_string();
        }
    }
    node
}

impl CraftingView {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut window = modal::window(state.instantiate(VIEW)?);
        for grid in [Grid::Recipes, Grid::Stock] {
            let spacing = window.root.find(grid.node()).and_then(|node| node.vars.get(SPACING).cloned());
            if let (Some(items), Some(spacing)) = (items_mut(&mut window, grid), spacing) {
                items.vars.insert(SPACING.into(), spacing);
            }
        }
        let template = items_mut(&mut window, Grid::Recipes).and_then(|items| items.children.pop()).unwrap_or_default();
        window.caption(TITLE, "");
        let mut view = Self { window, template, screen: (0, 0), grab: None };
        view.settle(state);
        state.ui.activate(view.window.id());
        Some(view)
    }

    pub fn settle(&mut self, state: &mut State) {
        if let Some(boot) = state.boot.as_ref() {
            crate::windows::autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
    }

    pub fn fit(&mut self, screen: (i32, i32)) {
        if self.screen != screen {
            self.screen = screen;
            modal::fit(&mut self.window, screen);
        }
    }

    pub fn fill<'a>(&mut self, grid: Grid, cells: impl Iterator<Item = Cell<'a>>) {
        let template = &self.template;
        let cells = cells.enumerate().map(|(index, cell)| build(template, grid, index, &cell)).collect();
        if let Some(items) = items_mut(&mut self.window, grid) {
            items.children = cells;
        }
    }

    pub fn visible(&self, grid: Grid) -> Range<usize> {
        let Some(items) = items(&self.window, grid) else { return 0..0 };
        let shown = |cell: &Node| cell.rect.y + cell.rect.h > 0 && cell.rect.y < items.rect.h;
        let first = items.children.iter().position(shown).unwrap_or(0);
        let last = items.children.iter().rposition(shown).map_or(first, |last| last + 1);
        first..last
    }

    pub fn title(&mut self, title: &str) {
        self.window.caption(TITLE, title);
    }

    pub fn describe(&mut self, texts: [String; 2]) {
        for (node, text) in TEXTS.into_iter().zip(texts) {
            self.window.caption(node, text);
        }
    }

    pub fn button(&mut self, button: CraftButton, crafter: Crafter, text: impl Fn(&str) -> String) {
        let (caption, enabled) = match (button, crafter) {
            (CraftButton::Kept, _) => return,
            (CraftButton::Hidden, _) => return self.window.show(CRAFT, false),
            (_, Crafter::Visitor) => (NOT_OWNER_TEXT, false),
            (CraftButton::Ready, Crafter::Owner) => (CRAFT_TEXT, true),
            (CraftButton::Refused(reason), Crafter::Owner) => (reason, false),
        };
        self.window.show(CRAFT, true);
        if let Some(node) = self.window.node_mut(CRAFT) {
            node.set_caption(&text(caption));
        }
        self.window.enable(CRAFT, enabled);
    }

    pub fn start_progress(&mut self) {
        self.window.show(CRAFT, false);
        self.window.show(PROGRESS, true);
    }

    pub fn stop_progress(&mut self) {
        self.window.show(PROGRESS, false);
    }

    pub fn show_button(&mut self) {
        self.window.show(CRAFT, true);
    }

    pub fn progress(&mut self, done: f64) {
        let Some(width) = self.window.root.find(CANCEL).map(|button| button.rect.w) else { return };
        if let Some(bar) = self.window.node_mut(BAR) {
            let height = bar.rect.h;
            bar.resize((f64::from(width) * done) as i32, height);
        }
    }

    pub fn pressed(&mut self, frame: &Frame, x: i32, y: i32) -> Option<Press> {
        if !self.window.accepts(frame, x, y) || self.window.is_disabled_at(x, y) {
            return None;
        }
        if self.window.drag_handle(x, y) {
            self.grab = modal::dialog(&self.window).map(|dialog| (x - dialog.rect.x, y - dialog.rect.y));
        }
        classify(&self.window.hit(x, y)?)
    }

    pub fn follow(&mut self, frame: &Frame, event: &Event) {
        match *event {
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let (Some((dx, dy)), Some(dialog)) = (self.grab, modal::dialog_mut(&mut self.window)) {
                    (dialog.rect.x, dialog.rect.y) = (x - dx, y - dy);
                }
                self.window.hover(x, y, false);
            }
            Event::Release { .. } => self.grab = None,
            Event::Wheel { steps, x, y } if self.window.accepts(frame, x as i32, y as i32) => {
                self.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn presses_resolve_to_cells_and_buttons() {
        assert_eq!(classify(&path(&["", "", "itemgrid_products", "", "recipe_12", "tooltip"])), Some(Press::Cell(Grid::Recipes, 12)));
        assert_eq!(classify(&path(&["", "", "itemgrid_inventory", "", "stock_0", "stock_icon_0"])), Some(Press::Cell(Grid::Stock, 0)));
        assert_eq!(classify(&path(&["", "", "itemgrid_mixer", "mixed_3", "tooltip"])), Some(Press::Cell(Grid::Mixer, 3)));
        assert_eq!(classify(&path(&["", "", CRAFT])), Some(Press::Craft));
        assert_eq!(classify(&path(&["", "", PROGRESS])), Some(Press::Cancel));
        assert_eq!(classify(&path(&["", ""])), None);
    }

    #[test]
    fn cells_show_their_count_only_when_there_is_something_left() {
        let named = |name: &str, children| Node { name: name.into(), children, ..Node::default() };
        let number = named(NUMBER_CONTAINER, vec![named(NUMBER, Vec::new())]);
        let template = named("", vec![named(BITMAP, Vec::new()), named(TOOL_TIP, Vec::new()), number]);
        let full = build(&template, Grid::Stock, 2, &Cell { name: "Lamp", count: 3 });
        assert_eq!((&*full.name, full.find(NUMBER).map(|n| n.caption.as_str())), ("stock_2", Some("3")));
        assert_eq!(full.find(TOOL_TIP).and_then(|tip| tip.var(TOOL_TIP_CAPTION)), Some("Lamp"));
        assert!(full.find("stock_icon_2").is_some());
        let empty = build(&template, Grid::Mixer, 0, &Cell { name: "", count: 0 });
        assert!(!empty.find(NUMBER_CONTAINER).unwrap().visible);
    }
}
