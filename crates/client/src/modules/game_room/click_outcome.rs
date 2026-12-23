use glam::DVec2;

use super::click::{self, ClickInput, ClickPlan, ObjectHit, RoomAction, Touched};
use super::pointing::{Gesture, active_surface, object_at, operation};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Modifiers, Placement, State};
use crate::modules::game_avatar::moving;
use crate::modules::game_furni::actions;
use crate::scene::placement::{floor_ghost, purchase_spot};

#[derive(Debug, Clone, Copy)]
struct Spot {
    floor: Option<(i32, i32)>,
    wall: bool,
}

pub(super) fn click(ctx: &mut Ctx, x: f32, y: f32) {
    let (plan, spot) = planned(ctx.state, x, y);
    follow(ctx, &plan, spot);
}

pub(super) fn touch(ctx: &mut Ctx, touched: Touched) {
    let state = &*ctx.state;
    let walkable = |id: i32| {
        let object = &state.furni.floor.get(&id)?.object;
        let kind = state.boot.as_ref()?.gamedata.furnidata.floor(object.type_id)?;
        (kind.canstandon || kind.cansiton || kind.canlayon).then_some((object.x, object.y))
    };
    let (object, floor) = match touched {
        Touched::Object(target) => {
            let surface = if let Target::Furni(id) = target { walkable(id) } else { None };
            (Some(ObjectHit { target, surface }), None)
        }
        Touched::Tile(x, y) => (None, Some((x, y))),
    };
    let plan = click::plan(ClickInput {
        operation: operation(state.placing),
        modifiers: Modifiers::default(),
        object,
        movable_unit: false,
        room_hit: floor.is_some(),
        floor,
        area_selection: state.area_selection.look_through(),
        playing_game: state.is_playing_game(),
    });
    follow(ctx, &plan, Spot { floor, wall: false });
}

fn follow(ctx: &mut Ctx, plan: &ClickPlan, spot: Spot) {
    notify(ctx, plan.notify);
    if let Some(tile) = plan.walk {
        walk_to(ctx, tile);
    }
    select(ctx, plan);
    match plan.rotate {
        Some(target @ Target::Furni(id)) if actions::can_manipulate(ctx.state, target) => actions::rotate(ctx, id),
        Some(Target::Unit(index)) => moving::rotate(ctx, index),
        _ => {}
    }
    match plan.pickup {
        Some(Target::Unit(index)) => moving::pick_up(ctx, index),
        Some(target) => actions::pickup(ctx, target),
        None => {}
    }
    match plan.room {
        RoomAction::Walk(tile) => walk_to(ctx, tile),
        RoomAction::Place => place(ctx, spot),
        RoomAction::MoveTo => match ctx.state.placing {
            Some(Placement::Move(_)) => actions::confirm_move(ctx),
            Some(Placement::MoveUnit(_)) => moving::confirm_move(ctx),
            _ => {}
        },
        RoomAction::Nothing => {}
    }
}

fn planned(state: &State, x: f32, y: f32) -> (ClickPlan, Spot) {
    let (lx, ly) = state.screen.room_point(x, y);
    let local = DVec2::new(lx, ly);
    let target = object_at(state, x, y, Gesture::Click);
    let object = target.map(|target| {
        let surface = match target {
            Target::Furni(id) => active_surface(state, id, local).map(|s| (s.x as i32, s.y as i32)),
            _ => None,
        };
        ObjectHit { target, surface }
    });
    let view = state.room.as_ref();
    let floor = view.and_then(|v| v.pick(local));
    let wall = view.is_some_and(|v| v.wall_spot(local).is_some());
    let plan = click::plan(ClickInput {
        operation: operation(state.placing),
        modifiers: state.modifiers,
        object,
        movable_unit: matches!(target, Some(Target::Unit(index)) if state.may_modify_objects() && moving::is_movable(state, index)),
        room_hit: object.is_none() || floor.is_some() || wall,
        floor,
        area_selection: state.area_selection.look_through(),
        playing_game: view.is_some_and(|v| v.playing_game),
    });
    (plan, Spot { floor, wall })
}

fn notify(ctx: &mut Ctx, target: Option<Target>) {
    match target {
        Some(Target::Furni(id)) => ctx.send("ClickFurni", |w| {
            w.int(id).int(0);
        }),
        Some(Target::WallItem(id)) => ctx.send("ClickFurni", |w| {
            w.int(-id).int(0);
        }),
        Some(Target::Unit(index)) => ctx.send("ClickCharacter", |w| {
            w.int(index);
        }),
        None => {}
    }
}

fn select(ctx: &mut Ctx, plan: &ClickPlan) {
    if let Some(target) = plan.select {
        ctx.state.selected = Some(target);
        ctx.emit(Event::Selected(Some(target)));
    }
    if plan.deselect && ctx.state.selected.is_some() {
        ctx.state.selected = None;
        ctx.emit(Event::Selected(None));
    }
}

fn place(ctx: &mut Ctx, Spot { floor, wall }: Spot) {
    if matches!(ctx.state.placing, Some(Placement::Purchase { .. } | Placement::PurchaseSurface(_))) {
        match purchase_spot(ctx.state, floor, wall) {
            Some(spot) => ctx.emit(Event::PurchasePlaced(spot)),
            None => ctx.state.placing = None,
        }
        return;
    }
    let hangs = matches!(ctx.state.placing, Some(Placement::Inventory { wall: true, .. } | Placement::Builder { wall: true, .. }));
    let ghost = |(tx, ty): (i32, i32)| floor_ghost(ctx.state).is_some_and(|g| (g.x, g.y) == (tx, ty));
    let placeable = match ctx.state.placing {
        _ if hangs => ctx.state.hover_wall.is_some(),
        Some(Placement::Pet(_) | Placement::Bot(_)) => floor.is_some(),
        _ => floor.is_some_and(ghost),
    };
    if let (false, Some((x, y))) = (hangs, floor) {
        ctx.emit(Event::TileClicked { x, y });
    }
    if !placeable {
        ctx.state.placing = None;
        ctx.state.builders_club.insert = None;
    }
}

fn walk_to(ctx: &mut Ctx, (x, y): (i32, i32)) {
    if !ctx.state.is_decorating() {
        ctx.emit(Event::TileClicked { x, y });
    }
}
