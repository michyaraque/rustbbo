use plugins::api::Sign;
use plugins::events::{Event as Heard, EventKind, Moved, Posed, Signed, UserArrived, UserMoved};
use plugins::objects::Tile;
use plugins::room::Pose;
use proto::messages::{PostureUpdate, SlideObjectBundle, UnitKind, UnitStatus, parse_statuses, parse_wired_movements};
use proto::wire::{Reader, WireResult};

use super::audience::Audience;
use super::desk::{pose_named, pose_of};
use super::people::user_of;
use crate::host::State;
use crate::modules::game_avatar::{Unit, own_unit};

const KINDS: [EventKind; 5] = [EventKind::Moved, EventKind::UserMoved, EventKind::UserArrived, EventKind::UserPosed, EventKind::UserSigned];
const SIGN: &str = "sign";

/// What an avatar does when a message arrives. The client still has it as it was.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stride {
    Moved { from: Tile, to: Tile, is_walking: bool },
    Arrived(Tile),
    Posed { pose: Pose, before: Pose },
    Signed(Sign),
}

/// The tile where an avatar is, or where it is about to be.
fn standing(unit: &Unit) -> Tile {
    let at = unit.motion.destination().unwrap_or_else(|| unit.motion.position());
    Tile { x: at.x.round() as i32, y: at.y.round() as i32 }
}

fn is_resting(pose: Pose) -> bool {
    !matches!(pose, Pose::Stand | Pose::Walk)
}

fn strides_of(unit: &Unit, status: &UnitStatus) -> [Option<Stride>; 4] {
    let (here, was) = (Tile { x: status.x, y: status.y }, standing(unit));
    let moved = match status.target {
        _ if status.keeps_place => None,
        Some((x, y, _)) => Some(Stride::Moved { from: here, to: Tile { x, y }, is_walking: true }),
        None => (was != here).then_some(Stride::Moved { from: was, to: here, is_walking: false }),
    };
    let before = pose_of(unit);
    let pose = match &status.posture_update {
        PostureUpdate::Set { posture, .. } => pose_named(posture),
        PostureUpdate::Default => Pose::Stand,
        PostureUpdate::Keep => before,
    };
    let arrived = (before == Pose::Walk && pose != Pose::Walk && status.target.is_none()).then_some(Stride::Arrived(here));
    let posed = (before != pose && (is_resting(before) || is_resting(pose))).then_some(Stride::Posed { pose, before });
    [moved, arrived, posed, signed(unit, status)]
}

/// The sign that goes up. The hotel repeats the one that is already up.
fn signed(unit: &Unit, status: &UnitStatus) -> Option<Stride> {
    let (_, number) = status.actions.iter().find(|(action, _)| action == SIGN)?;
    let number: u32 = number.parse().ok().filter(|&number| unit.actions.sign() != Some(number))?;
    Sign::ALL.get(number as usize).copied().map(Stride::Signed)
}

fn carried(from: (i32, i32), to: (i32, i32)) -> Option<Stride> {
    (from != to).then_some(Stride::Moved { from: Tile { x: from.0, y: from.1 }, to: Tile { x: to.0, y: to.1 }, is_walking: false })
}

fn read(state: &State, name: &str, r: &mut Reader, mut found: impl FnMut(i32, Stride)) -> WireResult<()> {
    match name {
        "UserUpdate" => {
            for status in parse_statuses(r)? {
                let Some(unit) = state.units.get(status.index).filter(|unit| unit.info.kind == UnitKind::User) else { continue };
                for stride in strides_of(unit, &status).into_iter().flatten() {
                    found(status.index, stride);
                }
            }
        }
        "SlideObjectBundle" => {
            if let Some((slide, _)) = SlideObjectBundle::parse(r)?.avatar
                && let Some(stride) = carried((slide.source.0, slide.source.1), (slide.target.0, slide.target.1))
            {
                found(slide.id, stride);
            }
        }
        _ => {
            for moved in parse_wired_movements(r)?.user_moves {
                if let Some(stride) = carried((moved.source.x, moved.source.y), (moved.target.x, moved.target.y)) {
                    found(moved.user_index, stride);
                }
            }
        }
    }
    Ok(())
}

/// Tells what the avatars do with a message that arrives. The steps go first,
/// one after another, so that they reach a plugin together. Nothing is read when nobody listens.
pub fn follow(state: &State, name: &str, body: &[u8], told: &mut Vec<Heard>, audience: &Audience) {
    if !matches!(name, "UserUpdate" | "SlideObjectBundle" | "WiredMovements") {
        return;
    }
    let [me_moves, moves, arrives, poses, signs] = KINDS.map(|kind| audience.hears(kind));
    if !(me_moves || moves || arrives || poses || signs) {
        return;
    }
    let own = own_unit(state);
    let mut others = Vec::new();
    let read = read(state, name, &mut Reader::new(body), |index, stride| match stride {
        Stride::Moved { from, to, is_walking } => {
            if me_moves && own == Some(index) {
                others.push(Moved { from, to, is_walking }.into());
            }
            if let Some(user) = moves.then(|| user_of(state, index)).flatten() {
                told.push(UserMoved { user, from, to, is_walking }.into());
            }
        }
        Stride::Signed(sign) => others.extend(signs.then(|| user_of(state, index)).flatten().map(|user| Signed { user, sign }.into())),
        Stride::Arrived(tile) => {
            others.extend(arrives.then(|| user_of(state, index)).flatten().map(|user| UserArrived { user, tile }.into()))
        }
        Stride::Posed { pose, before } => {
            others.extend(poses.then(|| user_of(state, index)).flatten().map(|user| Posed { user, pose, before }.into()));
        }
    });
    told.append(&mut others);
    if let Err(e) = read {
        log::debug!("{name}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use proto::messages::RoomUnit;
    use room::motion::MovingObject;

    use super::*;
    use crate::engine::Engine;

    const PIP: i32 = 3;

    fn pip() -> RoomUnit {
        RoomUnit {
            web_id: 7,
            name: "Pip".into(),
            motto: String::new(),
            figure: "hd-180-1".into(),
            index: PIP,
            x: 4,
            y: 5,
            z: 0.0,
            direction: 0,
            kind: UnitKind::User,
            sex: "M".into(),
            group_id: 0,
            group_name: String::new(),
            achievement_score: 0,
            moderator: false,
            collectibles: Default::default(),
            badges_rank: 0,
            room_group_role: 0,
            pet: None,
            rentable: None,
        }
    }

    fn state_with(posture: &str) -> Engine {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut unit = Unit::new(pip(), 0.0);
        unit.motion = MovingObject::at(DVec3::new(4.0, 5.0, 0.0));
        unit.posture = Some(posture.into());
        engine.state.units.insert(PIP, unit);
        engine
    }

    fn told(posture: &str, (x, y): (i32, i32), actions: &str, listened: &[EventKind]) -> Vec<Heard> {
        let engine = state_with(posture);
        let body = super::super::translate::body_of(|w| {
            w.int(1).int(PIP).int(x).int(y).str("0.0").int(2).int(2).int(0).str(actions).int(0);
        });
        let mut told = Vec::new();
        follow(&engine.state, "UserUpdate", &body, &mut told, &listened.iter().copied().collect());
        told
    }

    #[test]
    fn a_step_says_where_it_comes_from_and_goes() {
        let found = told("std", (4, 5), "/mv 5,5,0.0//", &KINDS);
        let [Heard::UserMoved(moved)] = &found[..] else { panic!("{found:?}") };
        assert_eq!((moved.user.name.as_str(), moved.from, moved.to), ("Pip", Tile { x: 4, y: 5 }, Tile { x: 5, y: 5 }));
        assert!(moved.is_walking);
    }

    #[test]
    fn who_stops_on_a_chair_arrives_and_sits() {
        let found = told("mv", (4, 5), "/sit 1.0//", &KINDS);
        let [Heard::UserArrived(arrived), Heard::UserPosed(posed)] = &found[..] else { panic!("{found:?}") };
        assert_eq!((arrived.tile, posed.before, posed.pose), (Tile { x: 4, y: 5 }, Pose::Walk, Pose::Sit));
    }

    #[test]
    fn a_sign_goes_up_once() {
        let found = told("std", (4, 5), "/sign 11//", &KINDS);
        assert!(matches!(&found[..], [Heard::UserSigned(signed)] if signed.sign == Sign::Heart));
        assert!(told("std", (4, 5), "/sign 99//", &KINDS).is_empty());
    }

    #[test]
    fn who_appears_somewhere_else_was_carried() {
        let found = told("std", (9, 9), "//", &KINDS);
        assert!(matches!(&found[..], [Heard::UserMoved(moved)] if !moved.is_walking && moved.to == Tile { x: 9, y: 9 }));
    }

    #[test]
    fn only_what_is_listened_to_is_told() {
        assert!(told("mv", (4, 5), "/sit 1.0//", &[EventKind::Moved, EventKind::Walk]).is_empty());
        assert_eq!(told("mv", (4, 5), "/sit 1.0//", &[EventKind::UserPosed]).len(), 1);
    }
}
