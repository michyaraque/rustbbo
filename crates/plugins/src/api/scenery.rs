use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Atmosphere, Direction, Ghost, GhostId, Guise, Light, LightId, Paint, Things};

/// How you see the room. Nobody else sees it, and everything goes back when the plugin stops.
#[plugin_macros::calls(Scenery)]
#[while_drawing]
pub trait SceneryHost {
    /// Paints some things. `Things::Users.hide()`, `user.tint(…)` and `furni.outline(…)` do the same.
    fn paint(&mut self, things: &Things, paint: &Paint);

    /// Takes away what was painted on some things. `Things::Users.clean()` does the same.
    fn clean(&mut self, things: &Things);

    /// Takes away everything the plugin painted, its ghosts, its lights, its air and its background.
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

    /// Shows a furni that only you see and nobody can touch, by its code. `class.show_ghost(…)` does the same. One of the wall
    /// hangs on the wall behind the tile: on the left one when it looks to the `East`, and on the right one to the `South`.
    fn show_ghost(&mut self, code: &str, tile: Tile, direction: Direction, state: i32);

    /// Takes away the ghosts of the plugin.
    fn remove_ghosts(&mut self);

    /// Shows some things as something they are not. `user.pretend_dance(…)` and `furni.pretend_state(…)` do the same.
    fn pretend(&mut self, things: &Things, guise: Guise);

    /// Puts a ghost in the room, with its height and its paint. `class.ghost(tile).show()` does the same. When the plugin has 200,
    /// no more are seen.
    fn place_ghost(&mut self, ghost: &Ghost) -> GhostId;

    /// Makes a ghost like another one. `id.change(&ghost)` does the same.
    fn change_ghost(&mut self, id: GhostId, ghost: &Ghost);

    /// Takes away one ghost. `id.remove()` does the same.
    fn remove_ghost(&mut self, id: GhostId);

    /// Turns on a light. `Light::on(&user).show()` does the same. When the plugin has 60, no more are seen. Nothing is lit when
    /// the processor draws the client because there is no graphics card.
    fn place_light(&mut self, light: &Light) -> LightId;

    /// Makes a light like another one. `id.change(&light)` does the same.
    fn change_light(&mut self, id: LightId, light: &Light);

    /// Turns off one light. `id.remove()` does the same.
    fn remove_light(&mut self, id: LightId);

    /// Turns off the lights of the plugin.
    fn remove_lights(&mut self);

    /// Gives this air to the room: its darkness, its lamps and its colours. `atmosphere.show()` does the same.
    fn set_atmosphere(&mut self, atmosphere: &Atmosphere);

    /// Goes back to the air the player has.
    fn usual_atmosphere(&mut self);
}
