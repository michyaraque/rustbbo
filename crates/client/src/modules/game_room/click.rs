use glam::DVec3;

use crate::engine::pick::Target;
use crate::host::Modifiers;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Idle,
    Move,
    Place,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectHit {
    pub target: Target,
    pub surface: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touched {
    Object(Target),
    Tile(i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomAction {
    Nothing,
    Walk((i32, i32)),
    MoveTo,
    Place,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickPlan {
    pub notify: Option<Target>,
    pub walk: Option<(i32, i32)>,
    pub select: Option<Target>,
    pub deselect: bool,
    pub rotate: Option<Target>,
    pub pickup: Option<Target>,
    pub room: RoomAction,
}

#[derive(Debug, Clone, Copy)]
pub struct ClickInput {
    pub operation: Operation,
    pub modifiers: Modifiers,
    pub object: Option<ObjectHit>,
    pub movable_unit: bool,
    pub room_hit: bool,
    pub floor: Option<(i32, i32)>,
    pub area_selection: bool,
    pub playing_game: bool,
}

pub fn plan(input: ClickInput) -> ClickPlan {
    let ClickInput { operation, modifiers, object, movable_unit, room_hit, floor, area_selection, playing_game } = input;
    let mut plan =
        ClickPlan { notify: None, walk: None, select: None, deselect: false, rotate: None, pickup: None, room: RoomAction::Nothing };
    let mut room_consumed = false;
    let mut keep_selection = false;
    if let Some(hit) = object {
        if modifiers.none() {
            plan.notify = Some(hit.target);
        }
        if operation == Operation::Idle
            && !area_selection
            && let Some(tile) = hit.surface
        {
            plan.walk = Some(tile);
            room_consumed = true;
        }
        match operation {
            Operation::Move => {
                keep_selection = true;
                plan.select = Some(hit.target);
            }
            Operation::Place => {}
            Operation::Idle => {
                let unit = matches!(hit.target, Target::Unit(_));
                if movable_unit && modifiers.only_shift() {
                    plan.rotate = Some(hit.target);
                } else if !area_selection || unit {
                    plan.select = Some(hit.target);
                } else {
                    plan.deselect = true;
                }
                if unit {
                    room_consumed |= !playing_game;
                    plan.pickup = (movable_unit && modifiers.only_ctrl()).then_some(hit.target);
                } else if !modifiers.none() {
                    match hit.target {
                        target @ Target::Furni(_) if modifiers.only_shift() => plan.rotate = Some(target),
                        target if modifiers.only_ctrl() => plan.pickup = Some(target),
                        _ => {}
                    }
                    room_consumed |= !playing_game;
                }
            }
        }
    }
    if !room_hit || room_consumed {
        return plan;
    }
    match operation {
        Operation::Move => {
            keep_selection = true;
            plan.room = RoomAction::MoveTo;
        }
        Operation::Place => plan.room = RoomAction::Place,
        Operation::Idle => {
            if let Some(tile) = floor {
                plan.room = RoomAction::Walk(tile);
            }
        }
    }
    if object.is_none() && !keep_selection {
        plan.deselect = true;
    }
    plan
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub location: DVec3,
    pub size: (i32, i32),
    pub height: f64,
    pub direction: i32,
    pub can_sit: bool,
}

pub fn active_surface(surface: Surface, scale: f64, local: (f64, f64)) -> Option<DVec3> {
    let (x, y) = (surface.location.x.trunc(), surface.location.y.trunc());
    let (mut w, mut l) = surface.size;
    if surface.direction == 90 || surface.direction == 270 {
        (w, l) = (l, w);
    }
    let (w, l) = (w.max(1), l.max(1));
    let sit = if surface.can_sit { 0.5 } else { 0.0 };
    let quarter = scale / 4.0;
    let m = (scale / 2.0 + local.0) / quarter;
    let v = (local.1 + (surface.height - sit) * scale / 2.0) / quarter;
    let tx = (x + (m + 2.0 * v) / 4.0).floor();
    let ty = (y - (m - 2.0 * v) / 4.0 + 1.0).floor();
    let inside = tx >= x && tx < x + w as f64 && ty >= y && ty < y + l as f64;
    inside.then(|| DVec3::new(tx, ty, if surface.can_sit { surface.height - 0.5 } else { surface.height }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers { ctrl: false, shift: false, alt: false };

    fn input(object: Option<ObjectHit>, floor: Option<(i32, i32)>) -> ClickInput {
        ClickInput { operation: Operation::Idle, modifiers: NONE, object, movable_unit: false, room_hit: true, floor, area_selection: false, playing_game: false }
    }

    fn furni(surface: Option<(i32, i32)>) -> Option<ObjectHit> {
        Some(ObjectHit { target: Target::Furni(9), surface })
    }

    #[test]
    fn clicking_a_floor_tile_walks_and_deselects() {
        let p = plan(input(None, Some((3, 4))));
        assert_eq!(p.room, RoomAction::Walk((3, 4)));
        assert!(p.deselect && p.notify.is_none() && p.select.is_none());
    }

    #[test]
    fn clicking_furni_selects_it_and_still_walks_to_the_floor_behind_it() {
        let p = plan(input(furni(None), Some((5, 2))));
        assert_eq!(p.select, Some(Target::Furni(9)));
        assert_eq!(p.notify, Some(Target::Furni(9)));
        assert_eq!(p.room, RoomAction::Walk((5, 2)));
        assert!(!p.deselect);
    }

    #[test]
    fn clicking_a_walkable_surface_walks_onto_it_instead_of_the_floor() {
        let p = plan(input(furni(Some((6, 6))), Some((5, 2))));
        assert_eq!(p.walk, Some((6, 6)));
        assert_eq!(p.room, RoomAction::Nothing);
        let blocked = plan(ClickInput { area_selection: true, ..input(furni(Some((6, 6))), Some((5, 2))) });
        assert_eq!(blocked.walk, None);
        assert!(blocked.deselect);
    }

    #[test]
    fn clicking_a_user_selects_without_walking() {
        let p = plan(input(Some(ObjectHit { target: Target::Unit(2), surface: None }), Some((1, 1))));
        assert_eq!(p.select, Some(Target::Unit(2)));
        assert_eq!(p.room, RoomAction::Nothing);
    }

    #[test]
    fn modifier_clicks_on_furni_rotate_or_pick_up_without_walking() {
        let shift = Modifiers { shift: true, ..NONE };
        let p = plan(ClickInput { modifiers: shift, ..input(furni(None), Some((1, 1))) });
        assert_eq!((p.rotate, p.notify, p.room), (Some(Target::Furni(9)), None, RoomAction::Nothing));
        let ctrl = Modifiers { ctrl: true, ..NONE };
        let p = plan(ClickInput { modifiers: ctrl, ..input(Some(ObjectHit { target: Target::WallItem(4), surface: None }), None) });
        assert_eq!(p.pickup, Some(Target::WallItem(4)));
    }

    #[test]
    fn modifier_clicks_turn_or_pick_up_only_plants_and_bots() {
        let clicked = |modifiers, movable_unit| {
            let unit = Some(ObjectHit { target: Target::Unit(3), surface: None });
            plan(ClickInput { modifiers, movable_unit, ..input(unit, Some((1, 1))) })
        };
        let shift = Modifiers { shift: true, ..NONE };
        let ctrl = Modifiers { ctrl: true, ..NONE };
        let turned = clicked(shift, true);
        assert_eq!((turned.rotate, turned.select, turned.room), (Some(Target::Unit(3)), None, RoomAction::Nothing));
        let picked = clicked(ctrl, true);
        assert_eq!((picked.pickup, picked.select), (Some(Target::Unit(3)), Some(Target::Unit(3))));
        let user = clicked(shift, false);
        assert_eq!((user.rotate, user.select), (None, Some(Target::Unit(3))));
        assert_eq!(clicked(ctrl, false).pickup, None);
    }

    #[test]
    fn moving_confirms_on_any_room_click_and_selects_a_clicked_furni() {
        let moving = |object| plan(ClickInput { operation: Operation::Move, ..input(object, None) });
        let p = moving(furni(Some((1, 1))));
        assert_eq!((p.select, p.room, p.walk), (Some(Target::Furni(9)), RoomAction::MoveTo, None));
        let p = moving(None);
        assert_eq!(p.room, RoomAction::MoveTo);
        assert!(!p.deselect);
    }

    #[test]
    fn a_game_in_the_room_lets_clicks_walk_through_avatars() {
        let unit = Some(ObjectHit { target: Target::Unit(3), surface: None });
        let walked = |playing_game| plan(ClickInput { playing_game, ..input(unit, Some((1, 1))) }).room;
        assert_eq!(walked(false), RoomAction::Nothing);
        assert_eq!(walked(true), RoomAction::Walk((1, 1)));
    }

    #[test]
    fn nothing_happens_in_the_room_when_no_plane_was_hit_under_an_object() {
        let p = plan(ClickInput { room_hit: false, ..input(furni(None), None) });
        assert_eq!(p.room, RoomAction::Nothing);
        assert_eq!(p.select, Some(Target::Furni(9)));
    }

    #[test]
    fn the_active_surface_follows_the_clicked_pixel() {
        let chair = Surface { location: DVec3::new(4.0, 5.0, 0.0), size: (1, 1), height: 1.0, direction: 0, can_sit: true };
        assert_eq!(active_surface(chair, 64.0, (0.0, -8.0)), Some(DVec3::new(4.0, 5.0, 0.5)));
        assert_eq!(active_surface(chair, 64.0, (0.0, 40.0)), None);
        let bed = Surface { location: DVec3::new(2.0, 2.0, 0.0), size: (2, 3), height: 1.5, direction: 0, can_sit: false };
        assert_eq!(active_surface(bed, 64.0, (0.0, -24.0)), Some(DVec3::new(3.0, 3.0, 1.5)));
        assert_eq!(active_surface(bed, 64.0, (64.0, -32.0)), None);
        let turned = Surface { direction: 90, ..bed };
        assert_eq!(active_surface(turned, 64.0, (64.0, -32.0)).map(|p| (p.x, p.y)), Some((4.0, 2.0)));
        assert_eq!(active_surface(turned, 64.0, (0.0, -40.0)).map(|p| (p.x, p.y)), Some((2.0, 2.0)));
    }
}
