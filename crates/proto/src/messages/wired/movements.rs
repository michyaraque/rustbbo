use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovePoint {
    pub x: i32,
    pub y: i32,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveType {
    Move,
    Slide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WiredUserMove {
    pub user_index: i32,
    pub source: MovePoint,
    pub target: MovePoint,
    pub move_type: MoveType,
    pub animation_time: i32,
    pub body_direction: i32,
    pub head_direction: i32,
    pub jump_power: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WiredFurniMove {
    pub furni_id: i32,
    pub source: MovePoint,
    pub target: MovePoint,
    pub animation_time: i32,
    pub rotation: i32,
    pub overshooting_distance: Option<i32>,
    pub curve_strength: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredWallItemMove {
    pub item_id: i32,
    pub direction_right: bool,
    pub old_wall: (i32, i32),
    pub old_offset: (i32, i32),
    pub new_wall: (i32, i32),
    pub new_offset: (i32, i32),
    pub animation_time: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserDirectionUpdate {
    pub user_index: i32,
    pub body_direction: i32,
    pub head_direction: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WiredMovements {
    pub user_moves: Vec<WiredUserMove>,
    pub furni_moves: Vec<WiredFurniMove>,
    pub wall_item_moves: Vec<WiredWallItemMove>,
    pub user_direction_updates: Vec<UserDirectionUpdate>,
}

const USER_MOVE: i32 = 0;
const FURNI_MOVE: i32 = 1;
const WALL_ITEM_MOVE: i32 = 2;
const USER_DIRECTION: i32 = 3;

pub fn js_number(s: &str) -> f64 {
    let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if t.is_empty() {
        return 0.0;
    }
    let radix = |prefix: [&str; 2], radix: u32| {
        prefix.iter().find_map(|p| t.strip_prefix(p)).map(|digits| match u64::from_str_radix(digits, radix) {
            Ok(v) if !digits.is_empty() => v as f64,
            _ => f64::NAN,
        })
    };
    if let Some(v) = radix(["0x", "0X"], 16).or_else(|| radix(["0o", "0O"], 8)).or_else(|| radix(["0b", "0B"], 2)) {
        return v;
    }
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    if unsigned == "Infinity" {
        return if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if !unsigned.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

fn optional(r: &mut Reader) -> WireResult<Option<i32>> {
    Ok(if r.bool()? { Some(r.int()?) } else { None })
}

fn points(r: &mut Reader) -> WireResult<(MovePoint, MovePoint)> {
    let (sx, sy, tx, ty) = (r.int()?, r.int()?, r.int()?, r.int()?);
    let sz = js_number(&r.str()?);
    let tz = js_number(&r.str()?);
    Ok((MovePoint { x: sx, y: sy, z: sz }, MovePoint { x: tx, y: ty, z: tz }))
}

fn user_move(r: &mut Reader) -> WireResult<WiredUserMove> {
    let (source, target) = points(r)?;
    let user_index = r.int()?;
    let move_type = if r.int()? == 0 { MoveType::Move } else { MoveType::Slide };
    let (animation_time, body_direction, head_direction) = (r.int()?, r.int()?, r.int()?);
    let jump_power = optional(r)?;
    Ok(WiredUserMove { user_index, source, target, move_type, animation_time, body_direction, head_direction, jump_power })
}

fn furni_move(r: &mut Reader) -> WireResult<WiredFurniMove> {
    let (source, target) = points(r)?;
    let (furni_id, animation_time, rotation) = (r.int()?, r.int()?, r.int()?);
    let overshooting_distance = optional(r)?;
    let curve_strength = optional(r)?;
    Ok(WiredFurniMove { furni_id, source, target, animation_time, rotation, overshooting_distance, curve_strength })
}

fn wall_item_move(r: &mut Reader) -> WireResult<WiredWallItemMove> {
    Ok(WiredWallItemMove {
        item_id: r.int()?,
        direction_right: r.bool()?,
        old_wall: (r.int()?, r.int()?),
        old_offset: (r.int()?, r.int()?),
        new_wall: (r.int()?, r.int()?),
        new_offset: (r.int()?, r.int()?),
        animation_time: r.int()?,
    })
}

pub fn parse_wired_movements(r: &mut Reader) -> WireResult<WiredMovements> {
    let mut out = WiredMovements::default();
    for _ in 0..r.int()?.max(0) {
        match r.int()? {
            USER_MOVE => out.user_moves.push(user_move(r)?),
            FURNI_MOVE => out.furni_moves.push(furni_move(r)?),
            WALL_ITEM_MOVE => out.wall_item_moves.push(wall_item_move(r)?),
            USER_DIRECTION => out.user_direction_updates.push(UserDirectionUpdate {
                user_index: r.int()?,
                body_direction: r.int()?,
                head_direction: r.int()?,
            }),
            _ => {}
        }
    }
    Ok(out)
}

fn write_optional(w: &mut Writer, v: Option<i32>) {
    w.bool(v.is_some());
    if let Some(v) = v {
        w.int(v);
    }
}

fn write_points(w: &mut Writer, s: MovePoint, t: MovePoint) {
    w.int(s.x).int(s.y).int(t.x).int(t.y).str(&s.z.to_string()).str(&t.z.to_string());
}

impl WiredMovements {
    pub fn write(&self, w: &mut Writer) {
        let total = self.user_moves.len() + self.furni_moves.len() + self.wall_item_moves.len() + self.user_direction_updates.len();
        w.int(total as i32);
        for m in &self.user_moves {
            w.int(USER_MOVE);
            write_points(w, m.source, m.target);
            w.int(m.user_index).int(i32::from(m.move_type == MoveType::Slide));
            w.int(m.animation_time).int(m.body_direction).int(m.head_direction);
            write_optional(w, m.jump_power);
        }
        for m in &self.furni_moves {
            w.int(FURNI_MOVE);
            write_points(w, m.source, m.target);
            w.int(m.furni_id).int(m.animation_time).int(m.rotation);
            write_optional(w, m.overshooting_distance);
            write_optional(w, m.curve_strength);
        }
        for m in &self.wall_item_moves {
            w.int(WALL_ITEM_MOVE).int(m.item_id).bool(m.direction_right);
            for (a, b) in [m.old_wall, m.old_offset, m.new_wall, m.new_offset] {
                w.int(a).int(b);
            }
            w.int(m.animation_time);
        }
        for d in &self.user_direction_updates {
            w.int(USER_DIRECTION).int(d.user_index).int(d.body_direction).int(d.head_direction);
        }
    }
}
