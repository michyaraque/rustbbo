use crate::engine::pick::Target;
use crate::host::{Ctx, Placement};

const FLOOR: i32 = 2;
const WALL: i32 = 1;
const QUARTER: i32 = 2;

pub fn use_object(ctx: &mut Ctx, target: Target) {
    match target {
        Target::Furni(id) => ctx.send("UseFurniture", |w| {
            w.int(id).int(0);
        }),
        Target::WallItem(id) => ctx.send("UseWallItem", |w| {
            w.int(id).int(0);
        }),
        Target::Unit(_) => {}
    }
}

pub fn rotate(ctx: &mut Ctx, id: i32) {
    let Some(f) = ctx.state.furni.floor.get(&id) else { return };
    let (x, y, dir) = (f.object.x, f.object.y, (f.object.direction / 45 + QUARTER) % 8);
    ctx.send("MoveObject", |w| {
        w.int(id).int(x).int(y).int(dir);
    });
}

pub fn pickup(ctx: &mut Ctx, target: Target) {
    let (kind, id) = match target {
        Target::Furni(id) => (FLOOR, id),
        Target::WallItem(id) => (WALL, id),
        Target::Unit(_) => return,
    };
    ctx.send("PickupObject", |w| {
        w.int(kind).int(id).bool(false);
    });
}

pub fn start_move(ctx: &mut Ctx, target: Target) {
    ctx.state.placing = match target {
        Target::Furni(id) => Some(Placement::Move(id)),
        Target::WallItem(id) => Some(Placement::MoveWall(id)),
        Target::Unit(_) => return,
    };
}
