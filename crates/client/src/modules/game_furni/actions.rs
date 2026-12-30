use assets::furni::FurniModel;
use room::scene::WallSpot;

use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Placement, State};
use crate::modules::game_furni::{ConfirmedMove, clicks, links};
use crate::modules::game_furni::widget::{DEFAULT_STATE, FurniWidget};
use crate::modules::game_pet::PetRequest;

const GUILD_ID_STUFF_INDEX: usize = 1;
const FLOOR: i32 = 2;
const WALL: i32 = 1;
const DEGREES_PER_DIRECTION: i32 = 45;
const MODERATOR: i32 = 5;
const ROOM_CONTROLLER: i32 = 1;

const FRIEND_FURNI_UNLOCKED: i32 = 0;
const FRIEND_FURNI_LOCKED: i32 = 1;
const BACKGROUND_COLOR_LOGIC: &str = "furniture_background_color";
const AREA_HIDE_LOGIC: &str = "furniture_area_hide";
pub const STICKIE_LOGIC: &str = "furniture_stickie";
const ONE_WAY_DOOR_LOGIC: &str = "furniture_one_way_door";
const RANDOM_STATE_LOGIC: &str = "furniture_randomstate";
const EXTERNAL_IMAGE_LOGIC: &str = "furniture_external_image_wallitem";
const LOOT_BOX_LOGIC: &str = "furniture_nft_reward_box";
const LOOT_BOX_CLOSED: i32 = 0;
const WHEEL_LOGIC: &str = "furniture_habbowheel";
pub const CLOTHING_LOGIC: &str = "furniture_purchasable_clothing";
pub const PLANT_SEED_LOGIC: &str = "furniture_monsterplant_seed";
const PET_PRODUCT_LOGIC: &str = "furniture_pet_customization";

pub fn model_of(state: &State, id: i32) -> Option<&FurniModel> {
    let f = state.furni.floor.get(&id)?;
    state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()
}

pub fn guild_of(state: &State, id: i32) -> Option<i32> {
    state.furni.floor.get(&id)?.object.data.values.strings().get(GUILD_ID_STUFF_INDEX)?.parse().ok()
}

pub fn logic_of(state: &State, id: i32) -> Option<&str> {
    model_of(state, id).map(|model| &*model.logic_type)
}

pub fn wall_logic_of(state: &State, id: i32) -> Option<&str> {
    let f = state.furni.wall.get(&id)?;
    let model = state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()?;
    Some(&model.logic_type)
}

pub fn is_owner(state: &State, furni_id: i32) -> bool {
    let owner_id = state.furni.floor.get(&furni_id).map(|furni| furni.object.owner_id);
    state.me.as_ref().is_some_and(|me| me.id > 0 && Some(me.id) == owner_id)
}

fn is_in_state(state: &State, furni_id: i32, wanted: i32) -> bool {
    state.furni.floor.get(&furni_id).is_some_and(|furni| furni.object.data.state_number() == wanted)
}

pub fn is_locked(state: &State, furni_id: i32) -> bool {
    is_in_state(state, furni_id, FRIEND_FURNI_LOCKED)
}

pub fn is_unlocked(state: &State, furni_id: i32) -> bool {
    is_in_state(state, furni_id, FRIEND_FURNI_UNLOCKED)
}

pub fn controls_whole_room(state: &State) -> bool {
    let is_staff = state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR);
    is_staff || state.room.as_ref().is_some_and(|room| room.rights.owner)
}

pub fn controls_room(state: &State) -> bool {
    controls_whole_room(state) || state.controller_level() >= ROOM_CONTROLLER
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseFrom {
    Room(room::furni::SpriteTag),
    Menu,
}

pub fn double_click(ctx: &mut Ctx, target: Target, tag: room::furni::SpriteTag) {
    if let Target::Furni(id) = target {
        links::calm(ctx.state, id);
    }
    match target {
        Target::Furni(id)
            if let Some(used) =
                logic_of(ctx.state, id).and_then(|logic| clicks::double_clicked(logic, tag, clicks::state_of(ctx.state, id))) =>
        {
            clicks::apply(ctx, id, used);
        }
        Target::Furni(id) if logic_of(ctx.state, id) == Some(AREA_HIDE_LOGIC) => {
            if tag.is_switch() {
                change_state(ctx, target, DEFAULT_STATE);
            } else {
                ctx.emit(Event::AreaHideRequested { furni_id: id });
            }
        }
        Target::Furni(id) if logic_of(ctx.state, id) == Some(BACKGROUND_COLOR_LOGIC) => {
            ctx.emit(Event::FurniWidget { furni_id: id, widget: FurniWidget::BackgroundColor });
        }
        Target::Furni(id) if logic_of(ctx.state, id) == Some(LOOT_BOX_LOGIC) && !is_in_state(ctx.state, id, LOOT_BOX_CLOSED) => {}
        Target::WallItem(id) if wall_logic_of(ctx.state, id) == Some(EXTERNAL_IMAGE_LOGIC) => {
            ctx.emit(Event::OpenWallPhoto { id });
            use_object(ctx, target);
        }
        _ => use_object(ctx, target),
    }
}

pub fn use_object(ctx: &mut Ctx, target: Target) {
    if let Target::Furni(id) = target {
        super::billboard::double_click(ctx, id);
    }
    let mut state = DEFAULT_STATE;
    let object = match target {
        Target::Furni(id) => Some((id, logic_of(ctx.state, id))),
        Target::WallItem(id) => Some((id, wall_logic_of(ctx.state, id))),
        Target::Unit(_) => None,
    };
    if let Some((id, Some(logic))) = object
        && let Some(widget) = FurniWidget::of_logic(logic)
        && (widget != FurniWidget::Engraving || is_locked(ctx.state, id))
    {
        ctx.emit(Event::FurniWidget { furni_id: id, widget });
        if !widget.also_uses_the_furni() {
            return;
        }
        state = widget.used_state();
    }
    match target {
        Target::Furni(id) if logic_of(ctx.state, id) == Some(AREA_HIDE_LOGIC) => ctx.emit(Event::AreaHideRequested { furni_id: id }),
        Target::Furni(id) if logic_of(ctx.state, id) == Some(CLOTHING_LOGIC) => ctx.emit(Event::ClothingFurniUsed { furni_id: id }),
        Target::Furni(id) if logic_of(ctx.state, id) == Some(PLANT_SEED_LOGIC) => ctx.emit(Event::Pet(PetRequest::PlantSeed { furni_id: id })),
        Target::Furni(id) if logic_of(ctx.state, id) == Some(PET_PRODUCT_LOGIC) => ctx.emit(Event::Pet(PetRequest::UseFurni { furni_id: id })),
        Target::Furni(id) if logic_of(ctx.state, id) == Some(ONE_WAY_DOOR_LOGIC) => ctx.send("EnterOneWayDoor", |w| {
            w.int(id);
        }),
        Target::Furni(id) if logic_of(ctx.state, id) == Some(RANDOM_STATE_LOGIC) => {
            if ctx.state.may_change_state(target) {
                ctx.send("SetRandomState", |w| {
                    w.int(id).int(0);
                });
            }
        }
        Target::Furni(id) if let Some(state) = logic_of(ctx.state, id).and_then(clicks::state_when_used) => change_state(ctx, target, state),
        Target::WallItem(id) if wall_logic_of(ctx.state, id) == Some(STICKIE_LOGIC) => ctx.send("GetItemData", |w| {
            w.int(id);
        }),
        Target::WallItem(id) if wall_logic_of(ctx.state, id) == Some(WHEEL_LOGIC) => ctx.send("SpinWheelOfFortune", |w| {
            w.int(id);
        }),
        _ => change_state(ctx, target, state),
    }
}

fn change_state(ctx: &mut Ctx, target: Target, state: i32) {
    if !ctx.state.may_change_state(target) {
        return;
    }
    match target {
        Target::Furni(id) => ctx.send("UseFurniture", |w| {
            w.int(id).int(state);
        }),
        Target::WallItem(id) => ctx.send("UseWallItem", |w| {
            w.int(id).int(0);
        }),
        Target::Unit(_) => {}
    }
}

pub fn can_manipulate(state: &State, target: Target) -> bool {
    let controller = state.controller_level() >= ROOM_CONTROLLER;
    let staff = state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR);
    let owner_id = match target {
        Target::Furni(id) => state.furni.floor.get(&id).map(|f| f.object.owner_id),
        Target::WallItem(id) => state.furni.wall.get(&id).map(|f| f.owner_id),
        Target::Unit(_) => None,
    };
    let owner = owner_id.is_some_and(|o| state.me.as_ref().is_some_and(|m| m.id == o));
    controller || staff || owner || state.has_free_furni_movements()
}

pub fn move_on_wall(ctx: &mut Ctx, id: i32, spot: WallSpot) {
    ctx.send("MoveWallItem", |w| {
        w.int(id).str(&spot.to_location_string());
    });
}

pub fn rotate(ctx: &mut Ctx, id: i32) {
    let state = &*ctx.state;
    if !state.may_modify_objects() {
        return;
    }
    let (Some(f), Some(view)) = (state.furni.floor.get(&id), state.room.as_ref()) else { return };
    let Some(model) = state.assets.peek(assets::gamedata::base_class(&f.class)).and_then(|l| l.library.furni.as_ref()) else { return };
    let location = glam::DVec3::new(f.object.x as f64, f.object.y as f64, f.object.z);
    let mut preview = super::moving::FurniMove::start(id, location, f.object.direction, model);
    if !preview.rotate(view, true) {
        return;
    }
    let (x, y, dir) = (f.object.x, f.object.y, preview.direction / DEGREES_PER_DIRECTION);
    ctx.send("MoveObject", |w| {
        w.int(id).int(x).int(y).int(dir);
    });
}

pub fn pickup(ctx: &mut Ctx, target: Target) {
    if !ctx.state.may_modify_objects() {
        return;
    }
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
    if !ctx.state.may_modify_objects() {
        return;
    }
    ctx.state.placing = match target {
        Target::Furni(id) => Some(Placement::Move(id)),
        Target::WallItem(id) => Some(Placement::MoveWall(id)),
        Target::Unit(_) => return,
    };
}

pub fn confirm_move(ctx: &mut Ctx) {
    if !ctx.state.may_modify_objects() {
        return;
    }
    ctx.state.placing = None;
    let Some(m) = ctx.state.furni.moving.take() else { return };
    let Some(f) = ctx.state.furni.floor.get_mut(&m.id) else { return };
    let at = f.motion.position();
    let (x, y) = (at.x as i32, at.y as i32);
    ctx.state.furni.confirmed = Some(ConfirmedMove { id: m.id, origin: m.origin, direction: m.origin_direction });
    f.object.x = x;
    f.object.y = y;
    f.object.z = at.z;
    f.object.direction = m.direction;
    let direction = m.direction.rem_euclid(360) / DEGREES_PER_DIRECTION;
    ctx.send("MoveObject", |w| {
        w.int(m.id).int(x).int(y).int(direction);
    });
}

pub fn undo_move(state: &mut State, id: i32) {
    let Some(before) = state.furni.confirmed.take_if(|before| before.id == id) else { return };
    let Some(f) = state.furni.floor.get_mut(&id) else { return };
    (f.object.x, f.object.y, f.object.z) = (before.origin.x as i32, before.origin.y as i32, before.origin.z);
    f.object.direction = before.direction;
    f.motion.set_location(before.origin);
    f.visual.set_direction(before.direction);
}
