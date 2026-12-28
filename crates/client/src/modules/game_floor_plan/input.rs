use proto::messages::UpdateFloorProperties;

use super::heightmap::Pointer;
use super::import::{self, DATA, ImportClick, ImportExportDialog};
use super::view::{self, COLORMAP, Click, MOUSE_CAPTURER, WALL_HEIGHT_LIMIT, WALL_SLIDER};
use super::{FloorPlanEditor, NAME, thickness_setting};
use crate::windows::dropdown::DropPopup;
use crate::host::{Alert, AlertKind, Ctx, Event, Focus};

const ROW_END: char = '\r';

fn limit_alert() -> Event {
    Event::Alert(Alert {
        kind: AlertKind::Simple { subtitle: String::new() },
        title: "${floor.plan.editor.alert}".into(),
        summary: "${floor.plan.editor.size.limit.exceeded}".into(),
    })
}

impl FloorPlanEditor {
    fn pointer(&mut self, ctx: &mut Ctx, event: Pointer, x: i32, y: i32) {
        let Some(view) = self.view.as_ref() else { return };
        let Some((px, py)) = view.bitmap_point(x, y) else { return };
        let tile = self.heightmap.to_tile(&self.plan, px, py);
        let outcome = self.heightmap.pointer(&mut self.plan, event, tile);
        if outcome.limit_reached {
            ctx.emit(limit_alert());
        }
        if outcome.changed {
            self.redraw_heightmap();
        }
    }

    fn pick_level(&mut self, x: i32) {
        let Some(view) = self.view.as_mut() else { return };
        let Some((local, width)) = view.local_x(COLORMAP, x) else { return };
        let levels = self.colors.len();
        let level = ((local as f64 / width as f64) * levels as f64) as u32 as i32;
        view.set_colormap_track(level, levels);
        self.heightmap.set_drawing_height(level);
    }

    fn pick_wall_height(&mut self, x: i32) {
        let Some(view) = self.view.as_mut() else { return };
        let Some((local, width)) = view.local_x(WALL_SLIDER, x) else { return };
        let height = ((local as f64 / width as f64) * WALL_HEIGHT_LIMIT as f64) as u32 as i32;
        view.update_wall_height(height);
        self.fixed_walls_height = height;
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let frame = &ctx.state.ui;
        if let Some(dialog) = self.import.as_mut().filter(|d| d.window.accepts(frame, x, y)) {
            if dialog.window.drag_handle(x, y) {
                dialog.drag = Some((x - dialog.window.origin.0, y - dialog.window.origin.1));
            }
            return;
        }
        let shift = ctx.state.modifiers.shift;
        let Some(view) = self.view.as_mut().filter(|v| v.window.accepts(frame, x, y)) else { return };
        if view.press_bars(x, y) {
            return;
        }
        let path = view.window.hit(x, y);
        match path.as_ref().and_then(|p| p.last()).map(String::as_str) {
            Some(MOUSE_CAPTURER) => self.pointer(ctx, Pointer::Down { shift }, x, y),
            Some(COLORMAP) => self.colormap_down = true,
            Some(WALL_SLIDER) => self.wall_slider_down = view.wall_controls_enabled(),
            _ if view.window.drag_handle(x, y) => view.drag = Some((x - view.window.origin.0, y - view.window.origin.1)),
            _ => {}
        }
    }

    pub(super) fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(dialog) = self.import.as_mut() {
            if let Some((dx, dy)) = dialog.drag {
                dialog.window.origin = (x - dx, y - dy);
            }
            dialog.window.hover(x, y, false);
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
        let Some(view) = self.view.as_mut().filter(|v| v.window.visible) else { return };
        if let Some((dx, dy)) = view.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.drag_lift(x);
        view.window.hover(x, y, false);
        if !(self.heightmap.is_drawing() || self.colormap_down || self.wall_slider_down) || !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let Some(path) = view.window.hit(x, y) else { return };
        match path.last().map(String::as_str) {
            Some(MOUSE_CAPTURER) if self.heightmap.is_drawing() => self.pointer(ctx, Pointer::Move, x, y),
            Some(COLORMAP) if self.colormap_down => self.pick_level(x),
            Some(WALL_SLIDER) if self.wall_slider_down => self.pick_wall_height(x),
            _ => {}
        }
    }

    pub(super) fn release(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(dialog) = self.import.as_mut() {
            dialog.drag = None;
        }
        self.colormap_down = false;
        self.wall_slider_down = false;
        let Some(view) = self.view.as_mut() else { return };
        view.drag = None;
        view.lift = None;
        let capturer = view.window.visible && view.targets(MOUSE_CAPTURER, x, y);
        if self.heightmap.is_drawing() || capturer {
            self.pointer(ctx, Pointer::Up, x, y);
        }
    }

    pub(super) fn wheel(&mut self, ctx: &mut Ctx, steps: i32, x: i32, y: i32) {
        let shift = ctx.state.modifiers.shift;
        if let Some(view) = self.view.as_mut().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) {
            view.wheel(x, y, steps, shift);
        }
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(popup) = self.popup.take() {
            let inside = popup.window.contains(x, y);
            if let (Some(index), Some(view)) = (popup.picked(x, y), self.view.as_mut()) {
                crate::windows::dropdown::Menus::select(view, popup.menu, index);
            }
            if inside {
                return;
            }
        }
        let frame = &ctx.state.ui;
        if let Some(path) = self.import.as_ref().filter(|d| d.window.accepts(frame, x, y)).and_then(|d| d.window.hit(x, y)) {
            if let Some(click) = import::classify(&path) {
                self.click_import(ctx, click);
            }
            return;
        }
        let Some(view) = self.view.as_ref().filter(|v| v.window.accepts(frame, x, y)) else { return };
        let Some(path) = view.window.hit(x, y) else { return };
        match path.last().map(String::as_str) {
            Some(COLORMAP) => self.pick_level(x),
            Some(WALL_SLIDER) if view.wall_controls_enabled() => self.pick_wall_height(x),
            Some(WALL_SLIDER) => {}
            _ => {
                if let Some(click) = view::classify(&path) {
                    self.click_editor(ctx, click);
                }
            }
        }
    }

    fn click_editor(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => self.set_visible(ctx, false),
            Click::Refresh => {
                self.preview_revision = None;
                self.update_preview();
            }
            Click::Save => self.save(ctx),
            Click::Reload => {
                let map = self.last_map.clone();
                self.plan.load(&map);
                self.publisher.comes_from(super::draft::Origin::Room);
                self.update_preview();
                self.refresh_heightmap();
                ctx.post(&proto::messages::GetOccupiedTiles);
                ctx.post(&proto::messages::GetRoomEntryTile);
            }
            Click::ImportExport => self.toggle_import(ctx),
            Click::Advanced => ctx.emit(Event::OpenAdvancedFloorEditor),
            Click::DirectionLeft => self.turn(1),
            Click::DirectionRight => self.turn(-1),
            Click::Zoom => {
                self.heightmap.toggle_zoom();
                self.refresh_heightmap();
            }
            Click::WallHeightToggle => {
                let Some(view) = self.view.as_mut() else { return };
                view.toggle_wall_height();
                if view.wall_height_selected() && self.fixed_walls_height == -1 {
                    self.fixed_walls_height = view.wall_number() - 1;
                }
            }
            Click::Mode(mode) => {
                self.heightmap.mode = mode;
                if let Some(view) = self.view.as_mut() {
                    view.set_mode(mode);
                }
            }
            Click::Menu(menu) => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                if let Some(view) = self.view.as_ref() {
                    self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.window, menu, ctx.state.ui.desktop);
                }
            }
        }
    }

    fn turn(&mut self, by: i32) {
        self.plan.set_entry_dir(self.plan.entry_dir() + by);
        self.ghost_direction = self.plan.entry_dir();
    }

    pub(super) fn save(&mut self, ctx: &mut Ctx) {
        let Some(view) = self.view.as_ref() else { return };
        if !self.may_save(ctx) {
            return;
        }
        (self.wall_thickness, self.floor_thickness) = view.thickness();
        let Some((door_x, door_y)) = self.plan.entry() else { return };
        let wall_height = if view.wall_height_selected() { self.fixed_walls_height } else { -1 };
        ctx.post(&UpdateFloorProperties {
            map: self.plan.data(),
            door_x,
            door_y,
            door_direction: self.plan.entry_dir(),
            wall_thickness: thickness_setting(self.wall_thickness),
            floor_thickness: thickness_setting(self.floor_thickness),
            wall_height,
        });
    }

    fn toggle_import(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = Self::screen(ctx);
        let dialog = self.import.get_or_insert_with(|| ImportExportDialog::new(&boot.content.ui.floor_plan.import_export.root, screen));
        if dialog.window.visible {
            dialog.window.visible = false;
            Self::release_focus(ctx);
            return;
        }
        dialog.window.visible = true;
        dialog.set_text(self.plan.data());
        let allowed = self.may_save(ctx);
        if let Some(dialog) = self.import.as_mut() {
            dialog.enable_save(allowed);
            dialog.raise = true;
        }
    }

    fn release_focus(ctx: &mut Ctx) {
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, DATA)) {
            ctx.state.focus = None;
        }
    }

    fn click_import(&mut self, ctx: &mut Ctx, click: ImportClick) {
        let Some(dialog) = self.import.as_mut() else { return };
        match click {
            ImportClick::Close => {
                dialog.window.visible = false;
                Self::release_focus(ctx);
            }
            ImportClick::Revert => {
                dialog.set_text(self.last_map.clone());
                if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, DATA)) {
                    focus.text.clone_from(&self.last_map);
                }
            }
            ImportClick::Save => {
                if !dialog.save_enabled() {
                    return;
                }
                let Some((door_x, door_y)) = self.plan.entry() else { return };
                ctx.post(&UpdateFloorProperties {
                    map: dialog.text.clone(),
                    door_x,
                    door_y,
                    door_direction: self.plan.entry_dir(),
                    wall_thickness: thickness_setting(self.wall_thickness),
                    floor_thickness: thickness_setting(self.floor_thickness),
                    wall_height: proto::messages::UNSET,
                });
            }
            ImportClick::Data => ctx.state.focus = Some(Focus::new(NAME, DATA, dialog.text.clone())),
        }
    }

    pub(super) fn new_line(&mut self, ctx: &mut Ctx) {
        if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, DATA)) {
            focus.insert(ROW_END.encode_utf8(&mut [0; 4]));
        }
    }

    pub(super) fn observe_typing(&mut self, ctx: &mut Ctx) {
        let Some(dialog) = self.import.as_mut() else { return };
        let focused = ctx.state.focus.as_ref().filter(|f| f.is(NAME, DATA));
        if let Some(focus) = focused
            && focus.text != dialog.text
        {
            dialog.set_text(focus.text.clone());
        }
        dialog.show_caret(focused.is_some());
    }
}
