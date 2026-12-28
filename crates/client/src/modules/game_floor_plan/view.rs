use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use ui::hscroll::{self, HPart, HRange};
use super::tools::DrawMode;
use crate::windows::dropdown::Menus;

pub const HEIGHTMAP_BITMAP: &str = "heightmap_bitmap";
pub const PREVIEW_BITMAP: &str = "preview_bitmap";
pub const COLORMAP: &str = "tile_height_colormap";
pub const GHOST: &str = "enterdirection_ghost_avatar";
pub const WALL_DROP: &str = "wall_thickness_drop";
pub const FLOOR_DROP: &str = "floor_thickness_drop";
pub const WALL_SLIDER: &str = "wall_height_slider";
pub const MOUSE_CAPTURER: &str = "mouse_capturer";
const HEIGHTMAP_WRAPPER: &str = "heightmap_wrapper";
const PREVIEW_WRAPPER: &str = "preview_wrapper";
const HEIGHTMAP_HSCROLL: &str = "heightmap_scroll_horizontal";
const PREVIEW_HSCROLL: &str = "preview_scroll_horizontal";
const COLORMAP_TRACK: &str = "tile_height_slider_track";
const WALL_TRACK: &str = "wall_height_slider_track";
const WALL_NUMBER: &str = "wall_height_number";
const WALL_CHECKBOX: &str = "walls_fixed_height_enabled_checkbox";
const WALL_CONTROLS: [&str; 4] = ["wall_height_text", WALL_NUMBER, WALL_SLIDER, WALL_TRACK];
const SAVE: &str = "save";
const RELOAD: &str = "reload";
const LEFT_BUTTONS: &str = "left_buttons";
const ADVANCED: &str = "advanced";
const BUTTON_GAP: i32 = 8;
const DISABLED_BLEND: f32 = 0.6;
pub const WALL_HEIGHT_LIMIT: i32 = 16;
pub const WHEEL_STEP: i32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Refresh,
    Save,
    Reload,
    ImportExport,
    Advanced,
    DirectionLeft,
    DirectionRight,
    Zoom,
    WallHeightToggle,
    Mode(DrawMode),
    Menu(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Heightmap,
    Preview,
}

impl Pane {
    const ALL: [Pane; 2] = [Pane::Heightmap, Pane::Preview];

    fn wrapper(self) -> &'static str {
        match self {
            Pane::Heightmap => HEIGHTMAP_WRAPPER,
            Pane::Preview => PREVIEW_WRAPPER,
        }
    }

    fn bitmap(self) -> &'static str {
        match self {
            Pane::Heightmap => HEIGHTMAP_BITMAP,
            Pane::Preview => PREVIEW_BITMAP,
        }
    }

    fn bar(self) -> &'static str {
        match self {
            Pane::Heightmap => HEIGHTMAP_HSCROLL,
            Pane::Preview => PREVIEW_HSCROLL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiftDrag {
    pane: Pane,
    grab: i32,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|n| match n.as_str() {
        "header_button_close" | "cancel" => Some(Click::Close),
        "refresh" => Some(Click::Refresh),
        SAVE => Some(Click::Save),
        RELOAD => Some(Click::Reload),
        ADVANCED => Some(Click::Advanced),
        "import_export" => Some(Click::ImportExport),
        "enterdirection_left" => Some(Click::DirectionLeft),
        "enterdirection_right" => Some(Click::DirectionRight),
        "zoom" => Some(Click::Zoom),
        WALL_CHECKBOX => Some(Click::WallHeightToggle),
        WALL_DROP => Some(Click::Menu(WALL_DROP)),
        FLOOR_DROP => Some(Click::Menu(FLOOR_DROP)),
        name => DrawMode::from_button(name).map(Click::Mode),
    })
}

fn bitmap_slot(node: &mut Node) {
    node.kind = "bitmap".into();
    node.vars.remove("asset_uri");
}

pub struct EditorView {
    pub window: Window,
    pub drag: Option<(i32, i32)>,
    pub lift: Option<LiftDrag>,
    h_scroll: [i32; 2],
}

impl Menus for EditorView {
    const MENUS: &'static [&'static str] = &[WALL_DROP, FLOOR_DROP];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl EditorView {
    pub fn new(layout: &Node, screen: (i32, i32)) -> Self {
        let mut window = Window::new(layout.clone()).in_context(Context::Desktop);
        if let Some(ghost) = window.node_mut(GHOST) {
            bitmap_slot(ghost);
        }
        window.arrange();
        window.center(screen);
        Self { window, drag: None, lift: None, h_scroll: [0; 2] }
    }

    pub fn add_advanced(&mut self, caption: &str) {
        let Some(mut button) = self.window.root.find(RELOAD).cloned() else { return };
        button.name = ADVANCED.into();
        button.rect.x += button.rect.w + BUTTON_GAP;
        button.set_caption(caption);
        if let Some(buttons) = self.window.node_mut(LEFT_BUTTONS) {
            buttons.children.push(button);
        }
        self.window.arrange();
    }

    pub fn show_advanced(&mut self, is_shown: bool) {
        self.window.show(ADVANCED, is_shown);
    }

    pub fn set_mode(&mut self, mode: DrawMode) {
        for m in DrawMode::ALL {
            let Some(node) = self.window.node_mut(m.button()) else { continue };
            if m == mode {
                node.state = State::Pressed;
            } else if node.state == State::Pressed {
                node.state = State::Default;
            }
        }
    }

    fn wrapper_width(&self, pane: Pane) -> i32 {
        self.window.root.find(pane.wrapper()).map_or(0, |n| n.rect.w)
    }

    fn range(&self, pane: Pane) -> HRange {
        let bitmap = self.window.root.find(pane.bitmap()).map_or(0, |n| n.rect.w);
        let visible = self.wrapper_width(pane);
        HRange { visible, extent: visible.max(bitmap), scroll: self.h_scroll[pane as usize] }
    }

    pub fn set_bitmap_size(&mut self, pane: Pane, size: (i32, i32)) {
        if let Some(node) = self.window.node_mut(pane.bitmap()) {
            node.rect.w = size.0;
            node.rect.h = size.1;
        }
        self.window.arrange();
        if let Some(list) = self.window.node_mut(pane.wrapper()) {
            let max = (list.extent - list.rect.h).max(0);
            if list.scroll > max {
                list.scroll = max;
                self.window.arrange();
            }
        }
        self.apply_h_scroll(pane);
    }

    fn apply_h_scroll(&mut self, pane: Pane) {
        let range = self.range(pane);
        let scroll = range.clamp(range.scroll);
        self.h_scroll[pane as usize] = scroll;
        if let Some(node) = self.window.node_mut(pane.bitmap()) {
            node.rect.x = -scroll;
        }
        if let Some(bar) = self.window.node_mut(pane.bar()) {
            hscroll::sync(bar, HRange { scroll, ..range });
        }
    }

    pub fn center_scrolls(&mut self) {
        for pane in Pane::ALL {
            if let Some(list) = self.window.node_mut(pane.wrapper()) {
                list.scroll = (list.extent - list.rect.h).max(0) / 2;
            }
            self.window.arrange();
            self.h_scroll[pane as usize] = self.range(pane).centered();
            self.apply_h_scroll(pane);
        }
    }

    pub fn set_ghost_size(&mut self, size: (i32, i32)) {
        if let Some(node) = self.window.node_mut(GHOST) {
            node.rect.w = size.0;
            node.rect.h = size.1;
        }
    }

    pub fn set_colormap_track(&mut self, level: i32, levels: i32) {
        let width = self.window.root.find(COLORMAP).map_or(0, |n| n.rect.w);
        if let Some(track) = self.window.node_mut(COLORMAP_TRACK) {
            track.rect.x = (level as f64 * (width as f64 / levels as f64)).trunc() as i32;
        }
    }

    pub fn wall_height_selected(&self) -> bool {
        self.window.root.find(WALL_CHECKBOX).is_some_and(|n| n.state == State::Selected)
    }

    pub fn toggle_wall_height(&mut self) {
        let selected = !self.wall_height_selected();
        self.window.select(WALL_CHECKBOX, selected);
        self.enable_wall_height(selected);
    }

    pub fn wall_number(&self) -> i32 {
        self.window.root.find(WALL_NUMBER).and_then(|n| n.caption.trim().parse().ok()).unwrap_or(1)
    }

    pub fn update_wall_height(&mut self, height: i32) {
        if height == -1 {
            self.window.select(WALL_CHECKBOX, false);
            self.enable_wall_height(false);
            return;
        }
        self.window.select(WALL_CHECKBOX, true);
        self.enable_wall_height(true);
        self.window.caption(WALL_NUMBER, (height + 1).to_string());
        let width = self.window.root.find(WALL_SLIDER).map_or(0, |n| n.rect.w);
        if let Some(track) = self.window.node_mut(WALL_TRACK) {
            track.rect.x = (height as f64 * (width as f64 / WALL_HEIGHT_LIMIT as f64)).trunc() as i32;
        }
    }

    fn enable_wall_height(&mut self, enabled: bool) {
        for name in WALL_CONTROLS {
            if let Some(node) = self.window.node_mut(name) {
                node.state = if enabled { State::Default } else { State::Disabled };
                node.blend = if enabled { 1.0 } else { DISABLED_BLEND };
            }
        }
    }

    pub fn wall_controls_enabled(&self) -> bool {
        self.window.root.find(WALL_SLIDER).is_some_and(|n| n.state != State::Disabled)
    }

    pub fn enable_save(&mut self, enabled: bool) {
        self.window.enable(SAVE, enabled);
    }

    pub fn thickness(&self) -> (usize, usize) {
        (self.selection(WALL_DROP).unwrap_or(0), self.selection(FLOOR_DROP).unwrap_or(0))
    }

    pub fn set_thickness(&mut self, wall: usize, floor: usize) {
        self.select(WALL_DROP, wall);
        self.select(FLOOR_DROP, floor);
    }

    pub fn local_x(&self, name: &str, x: i32) -> Option<(i32, i32)> {
        let r = self.window.rect_of(name)?;
        Some((x - r.x, r.w))
    }

    pub fn bitmap_point(&self, x: i32, y: i32) -> Option<(f64, f64)> {
        let r = self.window.rect_of(HEIGHTMAP_BITMAP)?;
        Some(((x - r.x) as f64, (y - r.y) as f64))
    }

    pub fn targets(&self, name: &str, x: i32, y: i32) -> bool {
        self.window.hit(x, y).is_some_and(|path| path.last().is_some_and(|n| n == name))
    }

    pub fn over(&self, name: &str, x: i32, y: i32) -> bool {
        self.window.rect_of(name).is_some_and(|r| r.contains(x, y))
    }

    pub fn press_bars(&mut self, x: i32, y: i32) -> bool {
        for pane in Pane::ALL {
            let Some(bar) = self.window.root.find(pane.bar()) else { continue };
            let Some(rect) = self.window.rect_of(pane.bar()) else { continue };
            if !rect.contains(x, y) || bar.state == State::Disabled {
                continue;
            }
            let origin = (rect.x - bar.rect.x, rect.y - bar.rect.y);
            let range = self.range(pane);
            match hscroll::part(bar, origin, (x, y)) {
                Some(HPart::Lift { grab }) => self.lift = Some(LiftDrag { pane, grab }),
                Some(part) => {
                    if let Some(scroll) = hscroll::press(bar, part, range) {
                        self.h_scroll[pane as usize] = scroll;
                        self.apply_h_scroll(pane);
                    }
                }
                None => {}
            }
            return true;
        }
        false
    }

    pub fn drag_lift(&mut self, x: i32) {
        let Some(LiftDrag { pane, grab }) = self.lift else { return };
        let (Some(bar), Some(rect)) = (self.window.root.find(pane.bar()), self.window.rect_of(pane.bar())) else { return };
        let Some(track_x) = hscroll::track_origin(bar, (rect.x - bar.rect.x, rect.y - bar.rect.y)) else { return };
        if let Some(scroll) = hscroll::drag(bar, grab, x - track_x, self.range(pane)) {
            self.h_scroll[pane as usize] = scroll;
            self.apply_h_scroll(pane);
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32, horizontal: bool) {
        if horizontal && self.over(HEIGHTMAP_WRAPPER, x, y) {
            self.h_scroll[Pane::Heightmap as usize] -= steps * WHEEL_STEP;
            self.apply_h_scroll(Pane::Heightmap);
            return;
        }
        self.window.scroll_at(x, y, -steps * WHEEL_STEP);
    }

    pub fn sync_scrolls(&mut self) {
        for pane in Pane::ALL {
            self.apply_h_scroll(pane);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    const HTML: &str = r#"<div theme="classic" id="root" class="absolute" params="">
          <ui-itemlist-vertical id="heightmap_wrapper" params="">
            <div class="container1" params="use_parent_graphic_context"/>
            <canvas id="heightmap_bitmap" params="input_event_processor use_parent_graphic_context"/>
            <div class="container2" params="use_parent_graphic_context"/>
          </ui-itemlist-vertical>
          <ui-scrollbar-vertical id="heightmap_scroll_vertical" params="" scrollable="heightmap_wrapper"/>
          <ui-scrollbar-horizontal id="heightmap_scroll_horizontal" params="">
            <ui-region id="decrement"/>
            <ui-region id="slider_track">
              <ui-region id="slider_bar"/>
            </ui-region>
            <ui-region id="increment"/>
          </ui-scrollbar-horizontal>
        </div>

        <style>
        #root {
          width: 120px;
          height: 140px;
        }

        #heightmap_wrapper {
          width: 100px;
          height: 100px;
        }

        .container1 {
          width: 30px;
          height: 29px;
        }

        #heightmap_bitmap {
          top: 29px;
          width: 100px;
          height: 100px;
        }

        .container2 {
          width: 15px;
          height: 29px;
        }

        #heightmap_scroll_vertical {
          left: 100px;
          width: 13px;
          height: 100px;
        }

        #heightmap_scroll_horizontal {
          top: 100px;
          width: 100px;
          height: 13px;
        }

        #decrement {
          width: 16px;
          height: 13px;
        }

        #slider_track {
          left: 16px;
          width: 68px;
          height: 13px;
        }

        #slider_bar {
          width: 24px;
          height: 13px;
        }

        #increment {
          left: 84px;
          width: 16px;
          height: 13px;
        }
        </style>"#;

    fn editor() -> EditorView {
        let root = crate::views::fixture(HTML);
        EditorView::new(&root, (400, 300))
    }

    #[test]
    fn bitmaps_wider_than_their_pane_scroll_horizontally() {
        let mut view = editor();
        view.set_bitmap_size(Pane::Heightmap, (300, 200));
        view.center_scrolls();
        assert_eq!(view.window.root.find(HEIGHTMAP_BITMAP).unwrap().rect.x, -100);
        assert_eq!(view.window.root.find("heightmap_wrapper").unwrap().scroll, 79);
        let bar = view.window.rect_of(HEIGHTMAP_HSCROLL).unwrap();
        assert!(view.press_bars(bar.x + 90, bar.y + 5));
        assert_eq!(view.window.root.find(HEIGHTMAP_BITMAP).unwrap().rect.x, -115);
        view.set_bitmap_size(Pane::Heightmap, (50, 20));
        assert_eq!(view.window.root.find(HEIGHTMAP_BITMAP).unwrap().rect.x, 0);
        assert_eq!(view.window.root.find("heightmap_wrapper").unwrap().scroll, 0);
    }

    #[test]
    fn clicks_map_to_the_reference_procedure() {
        assert_eq!(classify(&path(&["", "main_buttons", "right_buttons", "cancel"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", "buttons_itemlist", "set_enter_tile"])), Some(Click::Mode(DrawMode::SetEnterTile)));
        assert_eq!(classify(&path(&["", "zoom", "zoom"])), Some(Click::Zoom));
        assert_eq!(classify(&path(&["", "left_buttons", "advanced"])), Some(Click::Advanced));
        assert_eq!(classify(&path(&["", WALL_DROP, "_DROPLIST_REGION"])), Some(Click::Menu(WALL_DROP)));
        assert_eq!(classify(&path(&["", "heightmap_border"])), None);
    }
}
