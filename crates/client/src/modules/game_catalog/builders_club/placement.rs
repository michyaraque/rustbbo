use proto::messages::{BuilderPlacement, BuilderSpot};

use crate::host::{Ctx, Placement};

fn placing(ctx: &Ctx, wall: bool) -> bool {
    matches!(ctx.state.placing, Some(Placement::Builder { wall: w, .. }) if w == wall)
}

fn place(ctx: &mut Ctx, spot: BuilderSpot) {
    let Some(insert) = ctx.state.builders_club.insert.clone() else {
        ctx.state.placing = None;
        return;
    };
    let placement = BuilderPlacement { page_id: insert.page_id, offer_id: insert.offer_id, extra: insert.extra.clone(), spot };
    super::send(ctx, placement, false);
    if !insert.keep {
        ctx.state.placing = None;
        ctx.state.builders_club.insert = None;
    }
}

pub fn on_tile(ctx: &mut Ctx, x: i32, y: i32) {
    if !placing(ctx, false) {
        return;
    }
    let Some(ghost) = crate::scene::placement::floor_ghost(ctx.state).filter(|g| (g.x, g.y) == (x, y)) else { return };
    place(ctx, BuilderSpot::Floor { x, y, direction: ghost.wire_direction() });
}

pub fn on_wall(ctx: &mut Ctx, x: f32, y: f32) {
    if !placing(ctx, true) || ctx.state.over_ui(x, y) {
        return;
    }
    let Some(spot) = ctx.state.hover_wall else { return };
    place(ctx, BuilderSpot::Wall(spot.to_location_string()));
}
