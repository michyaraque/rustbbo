use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Direction, Ghost, GhostPosition, Guise, Paint, Things};

/// How you see the room. Nobody else sees it, and everything goes back when the plugin stops.
#[plugin_macros::calls(Scenery)]
#[while_drawing]
pub trait SceneryHost {
    /// Paints some things. `Things::Users.hide()`, `user.tint(…)` and `furni.outline(…)` do the same.
    fn paint(&mut self, things: &Things, paint: &Paint);

    /// Takes away what was painted on some things. `Things::Users.clean()` does the same.
    fn clean(&mut self, things: &Things);

    /// Takes away everything the plugin painted, its ghosts, its light and its background.
    fn clean_all(&mut self);

    /// Lights the room with a colour. The brightness goes from 0 (dark) to 255.
    fn light(&mut self, color: Color, brightness: u8);

    /// Goes back to the light of the room.
    fn usual_light(&mut self);

    /// Changes the colour behind the room.
    fn background(&mut self, color: Color);

    /// Goes back to the background of the room.
    fn usual_background(&mut self);

    /// Hides the walls, with what hangs on them.
    fn hide_walls(&mut self);

    /// Shows the walls again.
    fn show_walls(&mut self);

    /// Hides the floor. You can still walk on it.
    fn hide_floor(&mut self);

    /// Shows the floor again.
    fn show_floor(&mut self);

    /// Shows a local furni by code. Pass `(x, y)` for the stack height or `(x, y, z)` for an absolute floor height.
    /// Returns a ghost you can paint, or `None` for invalid input or when the plugin already has 200 ghosts.
    #[manual]
    fn show_ghost(&mut self, code: &str, tile: Tile, direction: Direction, state: i32);

    /// Takes away the ghosts of the plugin.
    fn remove_ghosts(&mut self);

    /// Shows some things as something they are not. `user.pretend_dance(…)` and `furni.pretend_state(…)` do the same.
    fn pretend(&mut self, things: &Things, guise: Guise);

    /// Accepts the early altitude-only plugin's call.
    #[doc(hidden)]
    #[manual]
    fn show_ghost_at_height(&mut self, code: &str, tile: Tile, direction: Direction, state: i32, height: f32);

    /// Creates a paintable ghost with an optional absolute height.
    #[doc(hidden)]
    fn show_ghost_with_handle(&mut self, code: &str, tile: Tile, direction: Direction, state: i32, height: Option<f32>) -> Option<Ghost>;
}

impl Scenery {
    /// Shows a local furni by code. Pass `(x, y)` for the stack height or `(x, y, z)` for an absolute floor height.
    /// Returns a ghost you can paint, or `None` for invalid input or when the plugin already has 200 ghosts.
    #[cfg_attr(not(target_family = "wasm"), track_caller)]
    pub fn show_ghost(&self, code: impl ToString, position: impl Into<GhostPosition>, direction: Direction, state: i32) -> Option<Ghost> {
        let GhostPosition { tile, height } = position.into();
        self.show_ghost_with_handle(code, tile, direction, state, height)
    }
}
