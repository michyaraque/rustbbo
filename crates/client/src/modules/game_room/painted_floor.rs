use render::Quad;
use room::scene::tile_shape;

use super::RoomView;
use crate::scene::dressing::PaintedTile;
use crate::scene::painter::{Owner, Painter};

/// Paints the floor of some tiles, under what stands on them. It is not in the pictures of the room.
pub(super) fn paint(view: &RoomView, tiles: &[PaintedTile], painter: &mut Painter, white: render::TexRect, center: [f32; 2]) {
    for PaintedTile { at, color, opacity } in tiles {
        let Some(height) = view.room_tile_height(at.0, at.1) else { continue };
        let Some(shape) = tile_shape(&view.geometry, *at, height) else { continue };
        let quad = Quad {
            origin: [shape.origin[0] + center[0], shape.origin[1] + center[1]],
            axis_x: shape.axis_u,
            axis_y: shape.axis_v,
            opacity: *opacity,
            ..Quad::sprite(white, 0.0, 0.0, false)
        };
        painter.push_owned(shape.sort, quad.tint(*color, u8::MAX), Owner::ScreenOnly);
    }
}
