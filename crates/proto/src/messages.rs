use crate::wire::{Reader, WireResult};

fn float(s: &str) -> f64 {
    s.trim().parse().unwrap_or(0.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct NavigatorSettings {
    pub home_room: i32,
    pub room_to_enter: i32,
}

impl NavigatorSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { home_room: r.int()?, room_to_enter: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomReady {
    pub model: String,
    pub room_id: i32,
}

impl RoomReady {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { model: r.string()?, room_id: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomProperty {
    pub key: String,
    pub value: String,
}

impl RoomProperty {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { key: r.string()?, value: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorHeightMap {
    pub small: bool,
    pub fixed_walls_height: i32,
    pub map: String,
}

impl FloorHeightMap {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { small: r.bool()?, fixed_walls_height: r.int()?, map: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightMap {
    pub width: i32,
    pub heights: Vec<i16>,
}

impl HeightMap {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let width = r.int()?;
        let count = r.int()?.max(0) as usize;
        let mut heights = Vec::with_capacity(count.min(r.remaining() / 2));
        for _ in 0..count {
            heights.push(r.short()?);
        }
        Ok(Self { width, heights })
    }

    pub fn height(raw: i16) -> Option<f64> {
        (raw >= 0).then(|| (raw & 0x3FFF) as f64 / 256.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomVisualizationSettings {
    pub walls_hidden: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
}

impl RoomVisualizationSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { walls_hidden: r.bool()?, wall_thickness: r.int()?, floor_thickness: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEntryTile {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl RoomEntryTile {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { x: r.int()?, y: r.int()?, direction: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StuffData {
    pub state: String,
    pub unique_serial: Option<(i32, i32)>,
}

impl StuffData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let word = r.int()?;
        let mut state = String::new();
        let mut serial_allowed = true;
        match word & 0xFF {
            0 => state = r.string()?,
            1 => {
                for _ in 0..r.int()?.max(0) {
                    let (k, v) = (r.string()?, r.string()?);
                    if k == "state" {
                        state = v;
                    }
                }
            }
            2 => {
                for i in 0..r.int()?.max(0) {
                    let s = r.string()?;
                    if i == 0 {
                        state = s;
                    }
                }
            }
            3 => {
                state = r.string()?;
                r.int()?;
            }
            5 => {
                for i in 0..r.int()?.max(0) {
                    let v = r.int()?;
                    if i == 0 {
                        state = v.to_string();
                    }
                }
            }
            6 => {
                state = r.string()?;
                r.int()?;
                r.int()?;
                for _ in 0..r.int()?.max(0) {
                    r.int()?;
                    for _ in 0..r.int()?.max(0) {
                        r.str()?;
                    }
                }
                serial_allowed = false;
            }
            7 => {
                state = r.string()?;
                r.int()?;
                r.int()?;
            }
            _ => {}
        }
        let unique_serial = if serial_allowed && word & 256 != 0 { Some((r.int()?, r.int()?)) } else { None };
        Ok(Self { state, unique_serial })
    }

    pub fn state_number(&self) -> i32 {
        self.state.trim().parse().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorObject {
    pub id: i32,
    pub type_id: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
    pub z: f64,
    pub size_z: f64,
    pub extra: i32,
    pub data: StuffData,
    pub owner_id: i32,
    pub static_class: Option<String>,
}

impl FloorObject {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let id = r.int()?;
        let type_id = r.int()?;
        let (x, y, direction) = (r.int()?, r.int()?, r.int()?);
        let z = float(&r.str()?);
        let size_z = float(&r.str()?);
        let extra = r.int()?;
        let data = StuffData::parse(r)?;
        r.int()?;
        r.int()?;
        let owner_id = r.int()?;
        let static_class = if type_id < 0 { Some(r.string()?) } else { None };
        Ok(Self { id, type_id, x, y, direction: (direction % 8) * 45, z, size_z, extra, data, owner_id, static_class })
    }
}

fn owners(r: &mut Reader) -> WireResult<()> {
    for _ in 0..r.int()?.max(0) {
        r.int()?;
        r.str()?;
    }
    Ok(())
}

pub fn parse_objects(r: &mut Reader) -> WireResult<Vec<FloorObject>> {
    owners(r)?;
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        out.push(FloorObject::parse(r)?);
    }
    Ok(out)
}

pub fn parse_object_remove(r: &mut Reader) -> WireResult<i32> {
    Ok(r.str()?.trim().parse().unwrap_or(0))
}

pub fn parse_object_data_update(r: &mut Reader) -> WireResult<(i32, StuffData)> {
    let id = r.str()?.trim().parse().unwrap_or(0);
    Ok((id, StuffData::parse(r)?))
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallItem {
    pub id: i32,
    pub type_id: i32,
    pub location: String,
    pub data: String,
    pub owner_id: i32,
}

impl WallItem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let id = r.str()?.trim().parse().unwrap_or(0);
        let type_id = r.int()?;
        let location = r.string()?;
        let data = r.string()?;
        r.int()?;
        r.int()?;
        let owner_id = r.int()?;
        Ok(Self { id, type_id, location, data, owner_id })
    }
}

pub fn parse_wall_items(r: &mut Reader) -> WireResult<Vec<WallItem>> {
    owners(r)?;
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        out.push(WallItem::parse(r)?);
    }
    Ok(out)
}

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
pub struct Chat {
    pub index: i32,
    pub text: String,
    pub gesture: i32,
    pub style: i32,
}

impl Chat {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { index: r.int()?, text: r.string()?, gesture: r.int()?, style: r.int()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Writer;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn floor_object_with_map_stuff_and_serial() {
        let b = body(|w| {
            w.int(0);
            w.int(1).int(7).int(30).int(3).int(4).int(10).str("1.5").str("1.0").int(0);
            w.int(1 | 256).int(1).str("state").str("2").int(5).int(100);
            w.int(-1).int(0).int(9);
        });
        let objs = parse_objects(&mut Reader::new(&b)).unwrap();
        assert_eq!(objs.len(), 1);
        let o = &objs[0];
        assert_eq!((o.id, o.type_id, o.x, o.y, o.direction, o.z), (7, 30, 3, 4, 90, 1.5));
        assert_eq!(o.data.state, "2");
        assert_eq!(o.data.unique_serial, Some((5, 100)));
        assert_eq!(o.owner_id, 9);
    }

    #[test]
    fn user_status_walk_and_sit() {
        let b = body(|w| {
            w.int(1).int(3).int(5).int(6).str("0.0").int(2).int(2).int(0).str("/mv 6,7,0.0/sit 0.5 1/").int(0);
        });
        let s = &parse_statuses(&mut Reader::new(&b)).unwrap()[0];
        assert_eq!((s.index, s.x, s.y, s.body), (3, 5, 6, 90));
        assert_eq!(s.target, Some((6, 7, 0.0)));
        assert_eq!(s.posture, Some(("sit".to_string(), 0.5)));
        assert!(s.sit_can_stand_up);
    }

    #[test]
    fn user_unit() {
        let b = body(|w| {
            w.int(1);
            w.int(42).str("Neo").str("hi").str("hd-180-1").int(0).int(3).int(4).str("0.0").int(2).int(1);
            w.str("M").int(0).int(0).str("").str("").int(10).bool(false).str("").str("").int(0).int(0).int(0);
        });
        let u = &parse_units(&mut Reader::new(&b)).unwrap()[0];
        assert_eq!((u.web_id, u.name.as_str(), u.kind, u.direction), (42, "Neo", UnitKind::User, 90));
    }
}
