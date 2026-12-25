mod casting;
mod gathering;
mod glowing;
mod mood;
mod own;
mod relief;
mod sources;

pub use self::gathering::{Lights, Owner, Source};
pub use self::mood::{Mood, Wishes};
pub use self::own::{Air, Holder, OwnLamp, turn_on};
pub use self::relief::Obstacle;
pub use self::sources::{Footprint, Ground, carried_flame, glows_of, glows_of_effect, shines_by_name};

use assets::furni::FurniModel;
use assets::gamedata::FurniType;
use glam::DVec3;
use render::{Projection, Surface};
use room::planes::PlaneKind;
use room::scene::PlaneShape;

use crate::modules::game_room::RoomView;

const LEFT_WALL: i32 = 90;
const OFF_THE_WALL: f64 = 0.35;
const LIGHTING: &str = "lighting";
const WINDOW: &str = "window";
const WINDOWS: [&str; 5] = ["window", "wndw", "_wdw", "windw", "windoor"];
const BARS: &str = "poster16";
const CLOTHES: &str = "clothing";

pub fn is_lamp(kind: &FurniType) -> bool {
    &*kind.category == LIGHTING || shines_by_name(&kind.classname)
}

pub fn is_window(category: &str, class: &str) -> bool {
    category == WINDOW || class == BARS || (WINDOWS.iter().any(|word| class.contains(word)) && !class.starts_with(CLOTHES))
}

pub fn is_lit(model: &FurniModel, state: i32) -> bool {
    let has_states = model.sizes.iter().any(|size| size.animations.len() > 1);
    state > 0 || !has_states
}

fn single(at: DVec3) -> [f32; 3] {
    at.to_array().map(|value| value as f32)
}

pub fn upright(at: DVec3) -> Surface {
    Surface::upright(single(at))
}

pub fn before_wall(at: DVec3, direction_degrees: i32) -> DVec3 {
    at + if direction_degrees == LEFT_WALL { DVec3::X } else { DVec3::Y } * OFF_THE_WALL
}

pub fn on_wall(at: DVec3, normal: DVec3) -> Surface {
    if normal.x.abs() > normal.y.abs() { Surface::facing_x(single(at)) } else { Surface::facing_y(single(at)) }
}

pub fn of_plane(shape: &PlaneShape) -> Surface {
    let normal = shape.normal;
    match shape.kind {
        PlaneKind::Landscape => Surface::UNLIT,
        _ if normal.z != 0.0 => Surface::floor(single(shape.loc)),
        _ => on_wall(shape.loc, normal),
    }
}

pub fn projection(view: &RoomView, center: [f32; 2], factor: f32) -> Projection {
    let origin = view.geometry.screen_point(DVec3::ZERO);
    let axis = |to: DVec3| {
        let moved = (view.geometry.screen_point(to) - origin) * f64::from(factor);
        [moved.x as f32, moved.y as f32]
    };
    let at = [center[0] + origin.x as f32 * factor, center[1] + origin.y as f32 * factor];
    let axes = [axis(DVec3::X), axis(DVec3::Y), axis(DVec3::Z)];
    let from_center = [center[0] - at[0], center[1] - at[1]];
    let [x, y, _] = axes;
    let whole = x[0] * y[1] - x[1] * y[0];
    if whole.abs() < f32::EPSILON {
        return Projection { focus: [0.0; 3], at, axes };
    }
    let across = (from_center[0] * y[1] - from_center[1] * y[0]) / whole;
    let down = (x[0] * from_center[1] - x[1] * from_center[0]) / whole;
    Projection { focus: [across, down, 0.0], at: center, axes }
}
