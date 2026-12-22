use glam::DVec3;

use super::Room;
use crate::host::{Frame, State};
use crate::scene::painter::Owner;

const CURSOR: &str = "TileCursor";
const CURSOR_HEIGHT_STATE: i32 = 6;
const CURSOR_ENABLED_STATE: i32 = 0;
const CURSOR_HEIGHT_SHOWN: f64 = 0.8;
const CURSOR_HEIGHT_LAYER: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TileCursor {
    pub(super) location: DVec3,
    pub(super) height: f64,
}

impl Room {
    pub(super) fn draw_tile_cursor(&mut self, state: &State, frame: &mut Frame) {
        let Some(tile) = self.tile_cursor.filter(|_| !state.screen.mouse_hidden) else { return };
        let (Some(view), Some(cursor)) = (state.room.as_ref(), state.assets.peek(CURSOR)) else { return };
        let (Some(sheet), Some((sx, sy, depth))) = (cursor.sheet, view.screen(tile.location)) else { return };
        let center = state.screen.center();
        self.cursor_layers.clear();
        let shown = if tile.height > CURSOR_HEIGHT_SHOWN { CURSOR_HEIGHT_STATE } else { CURSOR_ENABLED_STATE };
        let look = room::furni::FurniState::new(0, shown, 0);
        let scale = view.geometry.scale();
        self.cursor.layers("tile_cursor", &cursor.library, scale as u16, &look, &mut self.cursor_layers);
        if let Some(layer) = self.cursor_layers.get_mut(CURSOR_HEIGHT_LAYER) {
            layer.y -= (tile.height * scale / 2.0).round() as i32;
        }
        frame.painter.set_owner(Some(Owner::ScreenOnly));
        frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.cursor_layers, None);
        frame.painter.set_owner(None);
    }
}
