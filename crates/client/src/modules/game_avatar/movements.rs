use glam::DVec3;
use proto::messages::{MovePoint, MoveType, SlideObjectBundle, WiredMovements};
use room::motion::Move;

use super::pet;
use super::{POSTURE_DEFAULT, POSTURE_WALK, Unit, Units};
use crate::modules::game_room::RoomView;

fn set_move_posture(u: &mut Unit, kind: MoveType) {
    let slid = |current: &str| if current == POSTURE_WALK { POSTURE_DEFAULT.to_string() } else { current.to_string() };
    if let Some(pet) = &mut u.pet {
        if pet.object.figure.type_id == Some(pet::MONSTERPLANT) {
            return;
        }
        let posture = match kind {
            MoveType::Move => POSTURE_WALK.to_string(),
            MoveType::Slide => slid(&pet.object.posture),
        };
        pet.object.set_posture(&posture);
        return;
    }
    u.posture = Some(match kind {
        MoveType::Move => POSTURE_WALK.to_string(),
        MoveType::Slide => slid(u.posture.as_deref().unwrap_or_default()),
    });
}

pub(super) fn wired_movements(units: &mut Units, view: &RoomView, m: &WiredMovements, now: i64) {
    let point = |p: MovePoint| view.fixed_user_location(view.round_location(DVec3::new(p.x as f64, p.y as f64, p.z)));
    for mv in &m.user_moves {
        let Some(u) = units.map.get_mut(&mv.user_index) else { continue };
        let (body, head) = ((mv.body_direction % 8) * 45, (mv.head_direction % 8) * 45);
        u.can_stand_up = mv.move_type == MoveType::Slide && u.can_stand_up;
        u.body = body;
        u.head = head;
        if let Some(pet) = &mut u.pet {
            pet.object.set_direction(body, head);
        }
        let step = Move {
            target: Some(point(mv.target)),
            animation_time: Some(i64::from(mv.animation_time)),
            overshoot: None,
            curve: mv.jump_power.map(f64::from),
        };
        u.follow_the_hotel(point(mv.source), step, now as f64);
        u.base_y = 0.0;
        set_move_posture(u, mv.move_type);
    }
    for d in &m.user_direction_updates {
        let Some(u) = units.map.get_mut(&d.user_index) else { continue };
        let body = (d.body_direction % 8) * 45;
        u.body = body;
        u.head = body;
        if let Some(pet) = &mut u.pet {
            pet.object.set_direction(body, body);
        }
    }
}

pub(super) fn roller_slide(units: &mut Units, view: &RoomView, m: &SlideObjectBundle, now: i64) {
    let Some((slide, kind)) = m.avatar else { return };
    let Some(u) = units.map.get_mut(&slide.id) else { return };
    let point = |(x, y, z): (i32, i32, f64)| view.fixed_user_location(DVec3::new(x as f64, y as f64, z));
    u.follow_the_hotel(point(slide.source), Move::to(Some(point(slide.target))), now as f64);
    u.base_y = 0.0;
    u.can_stand_up = false;
    set_move_posture(u, kind);
}
