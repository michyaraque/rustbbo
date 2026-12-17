use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Placement};

const FLOOR: i32 = 2;
const WALL: i32 = 1;
const QUARTER: i32 = 2;
const DEGREES_PER_DIRECTION: i32 = 45;

const AREA_HIDE_LOGIC: &str = "furniture_area_hide";
pub const STICKIE_LOGIC: &str = "furniture_stickie";

fn logic_of(state: &crate::host::State, id: i32) -> Option<&str> {
    let f = state.furni.floor.get(&id)?;
    let model = state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()?;
    Some(&model.logic_type)
}

fn wall_logic_of(state: &crate::host::State, id: i32) -> Option<&str> {
    let f = state.furni.wall.get(&id)?;
    let model = state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()?;
    Some(&model.logic_type)
}

pub fn double_click(ctx: &mut Ctx, target: Target, tag: room::furni::SpriteTag) {
    match target {
        Target::Furni(id) if logic_of(ctx.state, id) == Some(AREA_HIDE_LOGIC) => {
            if tag.is_switch() {
                ctx.send("UseFurniture", |w| {
                    w.int(id).int(0);
                });
            } else {
                ctx.emit(Event::AreaHideRequested { furni_id: id });
            }
        }
        Target::WallItem(id) if wall_logic_of(ctx.state, id) == Some(STICKIE_LOGIC) => ctx.send("GetItemData", |w| {
            w.int(id);
        }),
        _ => use_object(ctx, target),
    }
}

pub fn use_object(ctx: &mut Ctx, target: Target) {
    match target {
        Target::Furni(id) if logic_of(ctx.state, id) == Some(AREA_HIDE_LOGIC) => ctx.emit(Event::AreaHideRequested { furni_id: id }),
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

pub fn confirm_move(ctx: &mut Ctx) {
    ctx.state.placing = None;
    let Some(m) = ctx.state.furni.moving.take() else { return };
    let Some(f) = ctx.state.furni.floor.get_mut(&m.id) else { return };
    let at = f.motion.position();
    let (x, y) = (at.x as i32, at.y as i32);
    f.object.x = x;
    f.object.y = y;
    f.object.z = at.z;
    f.object.direction = m.direction;
    let direction = m.direction.rem_euclid(360) / DEGREES_PER_DIRECTION;
    ctx.send("MoveObject", |w| {
        w.int(m.id).int(x).int(y).int(direction);
    });
}
