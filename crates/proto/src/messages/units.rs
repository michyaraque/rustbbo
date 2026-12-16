use crate::wire::{Reader, WireResult};

use super::float;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    User,
    Pet,
    Bot,
    RentableBot,
    Unknown(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomUnit {
    pub web_id: i32,
    pub name: String,
    pub motto: String,
    pub figure: String,
    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub z: f64,
    pub direction: i32,
    pub kind: UnitKind,
    pub sex: String,
}

fn worn(r: &mut Reader) -> WireResult<()> {
    r.str()?;
    for _ in 0..r.int()?.max(0) {
        r.int()?;
        r.int()?;
        r.int()?;
    }
    Ok(())
}

impl RoomUnit {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let web_id = r.int()?;
        let name = r.string()?;
        let motto = r.string()?;
        let figure = r.string()?;
        let index = r.int()?;
        let (x, y) = (r.int()?, r.int()?);
        let z = float(&r.str()?);
        let direction = r.int()?;
        let kind = r.int()?;
        let mut sex = String::new();
        let kind = match kind {
            1 => {
                sex = r.string()?;
                r.int()?;
                r.int()?;
                r.str()?;
                r.str()?;
                r.int()?;
                r.bool()?;
                r.str()?;
                worn(r)?;
                r.int()?;
                r.int()?;
                UnitKind::User
            }
            2 => {
                r.int()?;
                r.int()?;
                r.str()?;
                r.int()?;
                for _ in 0..6 {
                    r.bool()?;
                }
                r.int()?;
                r.str()?;
                UnitKind::Pet
            }
            3 => UnitKind::Bot,
            4 => {
                sex = r.string()?;
                r.int()?;
                r.str()?;
                for _ in 0..r.int()?.max(0) {
                    r.short()?;
                }
                UnitKind::RentableBot
            }
            other => UnitKind::Unknown(other),
        };
        Ok(Self { web_id, name, motto, figure, index, x, y, z, direction: (direction % 8) * 45, kind, sex })
    }
}

pub fn parse_units(r: &mut Reader) -> WireResult<Vec<RoomUnit>> {
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        out.push(RoomUnit::parse(r)?);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitStatus {
    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub z: f64,
    pub head: i32,
    pub body: i32,
    pub target: Option<(i32, i32, f64)>,
    pub posture: Option<(String, f64)>,
    pub sit_can_stand_up: bool,
    pub actions: Vec<(String, String)>,
}

impl UnitStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let index = r.int()?;
        let (x, y) = (r.int()?, r.int()?);
        let z = float(&r.str()?);
        let head = (r.int()? % 8) * 45;
        let body = (r.int()? % 8) * 45;
        r.int()?;
        let status = r.string()?;
        r.int()?;
        let mut target = None;
        let mut posture = None;
        let mut sit_can_stand_up = false;
        let mut actions = Vec::new();
        for part in status.split('/').filter(|p| !p.is_empty()) {
            let mut words = part.split(' ');
            let key = words.next().unwrap_or_default();
            let param = words.next().unwrap_or_default();
            match key {
                "mv" => {
                    let mut c = param.split(',');
                    let n = |s: Option<&str>| s.and_then(|v| v.trim().parse::<f64>().ok());
                    if let (Some(tx), Some(ty), Some(tz)) = (n(c.next()), n(c.next()), n(c.next())) {
                        target = Some((tx as i32, ty as i32, tz));
                    }
                }
                "sit" | "lay" => {
                    sit_can_stand_up = key == "sit" && words.next() == Some("1");
                    posture = Some((key.to_string(), float(param).abs()));
                }
                _ => actions.push((key.to_string(), param.to_string())),
            }
        }
        Ok(Self { index, x, y, z, head, body, target, posture, sit_can_stand_up, actions })
    }
}

pub fn parse_statuses(r: &mut Reader) -> WireResult<Vec<UnitStatus>> {
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        out.push(UnitStatus::parse(r)?);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserObject {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub sex: String,
    pub respect_left: i32,
}

impl UserObject {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, figure, sex) = (r.int()?, r.string()?, r.string()?, r.string()?);
        r.str()?;
        r.str()?;
        r.bool()?;
        r.int()?;
        let respect_left = r.int()?;
        Ok(Self { id, name, figure, sex, respect_left })
    }
}
