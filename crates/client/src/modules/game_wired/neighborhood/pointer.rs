use super::super::Wired;
use super::super::form::{Control, ControlId};
use super::super::hit::Hit;
use super::StrokeKind;
use crate::host::Ctx;

impl Wired {
    fn floor_tile(&self, id: ControlId, x: i32, y: i32) -> Option<(i32, i32)> {
        let name = Hit::Floor(id).name();
        let area = self.window_with(&name)?.rect_of(&name).filter(|r| r.contains(x, y))?;
        let Some(Control::Floor(drawing)) = self.editor.as_ref()?.form.control(id) else { return None };
        Some(drawing.tile_at(x - area.x, y - area.y, area.w))
    }

    pub(in super::super) fn press_floor(&mut self, ctx: &Ctx, id: ControlId, x: i32, y: i32) {
        let Some(tile) = self.floor_tile(id, x, y) else { return };
        let stroke = if ctx.state.modifiers.shift { StrokeKind::Rectangle } else { StrokeKind::Line };
        self.drawn_floor = Some(id);
        self.with_control(id, |control| {
            if let Control::Floor(drawing) = control {
                drawing.press(tile, stroke);
            }
        });
    }

    pub(in super::super) fn drag_floor(&mut self, x: i32, y: i32) {
        let Some(id) = self.drawn_floor else { return };
        let Some(tile) = self.floor_tile(id, x, y) else { return };
        let Some(Control::Floor(drawing)) = self.editor.as_mut().and_then(|e| e.form.control_mut(id)) else { return };
        if drawing.drag(tile) {
            self.with_control(id, |_| {});
        }
    }

    pub(in super::super) fn release_floor(&mut self) {
        let Some(id) = self.drawn_floor.take() else { return };
        if let Some(Control::Floor(drawing)) = self.editor.as_mut().and_then(|e| e.form.control_mut(id)) {
            drawing.release();
        }
    }
}
