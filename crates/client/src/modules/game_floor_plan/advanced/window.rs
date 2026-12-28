use ui::skin::State;
use ui::window::Window;

use super::canvas::{Canvas, Point};
use super::editor::{Editor, Spot, Tool};
use super::pattern::{Shape, Size};
use super::texts::Texts;
use crate::modules::game_floor_plan::colors::LEVELS;
use crate::windows::dropdown::{self, Menus};

pub const WINDOW: &str = "floor_plan_advanced";
pub const PLAN: &str = "plan";
pub const HEIGHT_BAR: &str = "height_bar";
pub const SHAPE_MENU: &str = "shape_menu";
pub const SIZE_MENU: &str = "size_menu";
const PLAN_BACK: &str = "plan_back";
const PLAN_REGION: &str = "plan_region";
const HEIGHT_MARK: &str = "height_mark";
const STAMP: &str = "stamp_button";
const NUMBERS: &str = "numbers_button";
const TOOL_BUTTONS: [(Tool, &str); Tool::ALL.len()] = [
    (Tool::Paint, "add_tile"),
    (Tool::Erase, "remove_tile"),
    (Tool::Raise, "increase_height"),
    (Tool::Lower, "decrease_height"),
    (Tool::Door, "set_enter_tile"),
    (Tool::Select, "select_tiles"),
    (Tool::Move, "move_view"),
];
const BUTTONS: [(&str, Click); 18] = [
    ("all_button", Click::SelectAll),
    ("none_button", Click::Deselect),
    ("fill_button", Click::Fill),
    ("delete_button", Click::Delete),
    ("copy_button", Click::Copy),
    ("lift_button", Click::Lift),
    ("up_button", Click::Raise(1)),
    ("down_button", Click::Raise(-1)),
    (STAMP, Click::Stamp),
    ("turn_button", Click::Turn),
    ("stop_button", Click::Stop),
    ("undo_button", Click::Undo),
    ("redo_button", Click::Redo),
    (NUMBERS, Click::Numbers),
    ("whole_button", Click::ShowAll),
    ("out_button", Click::Zoom(-1)),
    ("in_button", Click::Zoom(1)),
    ("save_button", Click::Save),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Tool(Tool),
    SelectAll,
    Deselect,
    Fill,
    Delete,
    Copy,
    Lift,
    Raise(i32),
    Numbers,
    Stamp,
    Turn,
    Stop,
    Undo,
    Redo,
    ShowAll,
    Zoom(i32),
    Save,
    Menu(&'static str),
}

impl Click {
    pub fn of(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|name| {
            let button = BUTTONS.iter().find(|(button, _)| button == name).map(|(_, click)| *click);
            let tool = || TOOL_BUTTONS.iter().find(|(_, button)| button == name).map(|(tool, _)| Self::Tool(*tool));
            let menu = || AdvancedWindow::MENUS.iter().find(|menu| *menu == name).map(|menu| Self::Menu(menu));
            button.or_else(tool).or_else(menu)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Plan(Point),
    HeightBar,
}

pub fn captions(texts: &Texts) -> [(&'static str, String); 23] {
    let words = [
        (WINDOW, texts.title),
        ("select_tiles", texts.select),
        ("move_view", texts.pan),
        ("selection_label", texts.selection),
        ("all_button", texts.all),
        ("none_button", texts.none),
        ("fill_button", texts.fill),
        ("delete_button", texts.delete),
        ("copy_button", texts.copy),
        ("lift_button", texts.lift),
        (NUMBERS, texts.numbers),
        ("shape_label", texts.shapes),
        (STAMP, texts.stamp),
        ("turn_button", texts.turn),
        ("stop_button", texts.stop),
        ("undo_button", texts.undo),
        ("redo_button", texts.redo),
        ("whole_button", texts.whole),
        ("out_button", "-"),
        ("in_button", "+"),
        ("save_button", texts.save),
        ("up_button", texts.raise),
        ("down_button", texts.lower),
    ];
    words.map(|(name, caption)| (name, caption.to_owned()))
}

pub struct AdvancedWindow {
    pub window: Window,
    pub shape: Shape,
    pub size: Size,
}

impl Menus for AdvancedWindow {
    const MENUS: &'static [&'static str] = &[SHAPE_MENU, SIZE_MENU];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl AdvancedWindow {
    pub fn new(mut window: Window, texts: &Texts) -> Self {
        dropdown::populate(&mut window, SHAPE_MENU, texts.shape_names.map(str::to_owned).to_vec(), 0);
        let mut made = Self { window, shape: Shape::default(), size: Shape::default().sizes()[0] };
        made.list_sizes();
        made.window.arrange();
        made
    }

    fn list_sizes(&mut self) {
        let sizes = self.shape.sizes();
        let usual = sizes.iter().position(|size| *size == self.size).unwrap_or(sizes.len().min(3) - 1);
        self.size = sizes[usual];
        let names = sizes.iter().map(|(width, length)| format!("{width} x {length}")).collect();
        dropdown::populate(&mut self.window, SIZE_MENU, names, usual as i32);
    }

    pub fn pick(&mut self, menu: &str, index: usize) {
        self.select(menu, index);
        if menu == SHAPE_MENU {
            self.shape = Shape::ALL.get(index).copied().unwrap_or_default();
            self.list_sizes();
        } else if let Some(size) = self.shape.sizes().get(index) {
            self.size = *size;
        }
    }

    pub fn plan_size(&self) -> Point {
        self.window.rect_of(PLAN).map_or((0, 0), |area| (area.w, area.h))
    }

    pub fn bar_size(&self) -> Point {
        self.window.rect_of(HEIGHT_BAR).map_or((0, 0), |area| (area.w, area.h))
    }

    pub fn in_plan(&self, (x, y): Point) -> Point {
        self.window.rect_of(PLAN).map_or((0, 0), |area| (x - area.x, y - area.y))
    }

    pub fn part(&self, (x, y): Point) -> Option<Part> {
        let path = self.window.hit(x, y)?;
        match path.last()?.as_str() {
            PLAN | PLAN_REGION | PLAN_BACK => Some(Part::Plan(self.in_plan((x, y)))),
            HEIGHT_BAR => Some(Part::HeightBar),
            _ => None,
        }
    }

    pub fn height_at(&self, x: i32) -> i32 {
        let Some(area) = self.window.rect_of(HEIGHT_BAR) else { return 0 };
        ((x - area.x) * LEVELS / area.w.max(1)).clamp(0, LEVELS - 1)
    }

    fn set_state(&mut self, name: &str, wanted: State, usual: State) {
        let Some(now) = self.window.root.find(name).map(|node| node.state) else { return };
        let new = if wanted != usual {
            wanted
        } else if matches!(now, State::Pressed | State::Disabled) {
            usual
        } else {
            now
        };
        if new != now
            && let Some(node) = self.window.node_mut(name)
        {
            node.state = new;
        }
    }

    fn enable(&mut self, name: &str, is_enabled: bool) {
        self.set_state(name, if is_enabled { State::Default } else { State::Disabled }, State::Default);
    }

    fn hold(&mut self, name: &str, is_held: bool) {
        self.set_state(name, if is_held { State::Pressed } else { State::Default }, State::Default);
    }

    pub fn refresh(&mut self, editor: &Editor, canvas: &Canvas, texts: &Texts, may_save: bool, has_numbers: bool) {
        for (tool, button) in TOOL_BUTTONS {
            self.hold(button, tool == editor.tool && !editor.is_placing());
        }
        self.hold(STAMP, editor.is_placing());
        self.hold(NUMBERS, has_numbers);
        let is_selected = editor.selection().count() > 0;
        for (name, is_enabled) in [
            ("none_button", is_selected),
            ("fill_button", is_selected),
            ("delete_button", is_selected),
            ("copy_button", is_selected),
            ("lift_button", is_selected),
            ("up_button", is_selected),
            ("down_button", is_selected),
            ("turn_button", editor.is_placing()),
            ("stop_button", editor.is_placing()),
            ("undo_button", editor.can_undo()),
            ("redo_button", editor.can_redo()),
            ("out_button", canvas.can_zoom(-1)),
            ("in_button", canvas.can_zoom(1)),
            ("save_button", may_save),
        ] {
            self.enable(name, is_enabled);
        }
        self.window.caption("tool_label", if editor.is_placing() { texts.stamp } else { texts.tool(editor.tool) });
        self.window.caption("height_label", format!("{}: {}", texts.height, editor.height()));
        self.window.caption("zoom_label", format!("x{}", canvas.zoom()));
        let bar = self.window.root.find(HEIGHT_BAR).map(|bar| (bar.rect.x, bar.rect.w));
        if let Some(((left, width), mark)) = bar.zip(self.window.node_mut(HEIGHT_MARK)) {
            mark.rect.x = left + (2 * editor.height() + 1) * width / (2 * LEVELS) - mark.rect.w / 2;
        }
    }

    pub fn say(&mut self, status: String, hint: &str) {
        self.window.caption("status_line", status);
        self.window.caption("hint_line", hint);
    }
}

pub fn status(editor: &Editor, pointer: Option<Spot>, texts: &Texts) -> String {
    let mut parts = Vec::new();
    if let Some((x, y)) = pointer.filter(|spot| Canvas::is_floor(*spot)) {
        parts.push(format!("{}: {x}, {y}", texts.tile));
        let height = editor.plan().height_at(x, y);
        if height >= 0 {
            parts.push(format!("{}: {height}", texts.height));
        }
    }
    if let Some((width, length)) = editor.area().map(|area| area.size()) {
        parts.push(format!("{width} x {length}"));
    }
    let selected = editor.selection().count();
    if selected > 0 {
        parts.push(format!("{}: {selected}", texts.selection));
    }
    parts.join("   ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_is_told_by_the_nearest_known_name() {
        let click = |names: &[&str]| Click::of(&names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>());
        assert_eq!(click(&[WINDOW, "add_tile", "add_tile_icon"]), Some(Click::Tool(Tool::Paint)));
        assert_eq!(click(&[WINDOW, "in_button"]), Some(Click::Zoom(1)));
        assert_eq!(click(&[WINDOW, SIZE_MENU, "arrow"]), Some(Click::Menu(SIZE_MENU)));
        assert_eq!(click(&[WINDOW, PLAN_REGION]), None);
    }
}
