use crate::wire::{Reader, WireResult};

use super::float;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StuffData {
    pub state: String,
    pub unique_serial: Option<(i32, i32)>,
    pub chest_name: String,
    pub values: StuffValues,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum StuffValues {
    #[default]
    Legacy,
    Map(Vec<(String, String)>),
    Strings(Vec<String>),
    VoteResult(i32),
    Ints(Vec<i32>),
    Crackable {
        hits: i32,
        target: i32,
    },
    HighScore(HighScore),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct HighScore {
    pub score_type: i32,
    pub clear_type: i32,
    pub entries: Vec<HighScoreEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct HighScoreEntry {
    pub score: i32,
    pub users: Vec<String>,
}

impl HighScore {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let score_type = r.int()?;
        let clear_type = r.int()?;
        let mut entries = Vec::new();
        for _ in 0..r.int()?.max(0) {
            let score = r.int()?;
            let mut users = Vec::new();
            for _ in 0..r.int()?.max(0) {
                users.push(r.string()?);
            }
            entries.push(HighScoreEntry { score, users });
        }
        Ok(Self { score_type, clear_type, entries })
    }
}

impl StuffValues {
    pub fn int(&self, index: usize) -> Option<i32> {
        match self {
            Self::Ints(v) => v.get(index).copied(),
            _ => None,
        }
    }

    pub fn strings(&self) -> &[String] {
        match self {
            Self::Strings(v) => v,
            _ => &[],
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        match self {
            Self::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()),
            _ => None,
        }
    }
}

const UNIQUE: i32 = 256;
const RARITY: &str = "rarity";

impl StuffData {
    pub fn rarity_level(&self) -> Option<i32> {
        self.values.get(RARITY)?.parse().ok().filter(|level| *level >= 0)
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let word = r.int()?;
        let mut state = String::new();
        let mut chest_name = String::new();
        let mut serial_allowed = true;
        let mut values = StuffValues::Legacy;
        match word & 0xFF {
            0 => state = r.string()?,
            1 => {
                let mut map = Vec::new();
                for _ in 0..r.int()?.max(0) {
                    let (k, v) = (r.string()?, r.string()?);
                    match k.as_str() {
                        "state" => state.clone_from(&v),
                        "chest_name" => chest_name.clone_from(&v),
                        _ => {}
                    }
                    map.push((k, v));
                }
                values = StuffValues::Map(map);
            }
            2 => {
                let mut list = Vec::new();
                for i in 0..r.int()?.max(0) {
                    let s = r.string()?;
                    if i == 0 {
                        state.clone_from(&s);
                    }
                    list.push(s);
                }
                values = StuffValues::Strings(list);
            }
            3 => {
                state = r.string()?;
                values = StuffValues::VoteResult(r.int()?);
            }
            5 => {
                let mut list = Vec::new();
                for i in 0..r.int()?.max(0) {
                    let v = r.int()?;
                    if i == 0 {
                        state = v.to_string();
                    }
                    list.push(v);
                }
                values = StuffValues::Ints(list);
            }
            6 => {
                state = r.string()?;
                values = StuffValues::HighScore(HighScore::parse(r)?);
                serial_allowed = false;
            }
            7 => {
                state = r.string()?;
                let hits = r.int()?;
                values = StuffValues::Crackable { hits, target: r.int()? };
            }
            _ => {}
        }
        let unique_serial = if serial_allowed && word & UNIQUE != 0 { Some((r.int()?, r.int()?)) } else { None };
        Ok(Self { state, unique_serial, chest_name, values })
    }

    pub fn state_number(&self) -> i32 {
        self.state.trim().parse().unwrap_or(0)
    }

    pub fn write(&self, w: &mut crate::wire::Writer) {
        let serial = if self.unique_serial.is_some() { UNIQUE } else { 0 };
        match &self.values {
            StuffValues::Legacy => {
                w.int(serial).str(&self.state);
            }
            StuffValues::Map(map) => {
                w.int(1 | serial).int(map.len() as i32);
                for (key, value) in map {
                    w.str(key).str(value);
                }
            }
            StuffValues::Strings(values) => {
                w.int(2 | serial).int(values.len() as i32);
                for value in values {
                    w.str(value);
                }
            }
            StuffValues::VoteResult(result) => {
                w.int(3 | serial).str(&self.state).int(*result);
            }
            StuffValues::Ints(values) => {
                w.int(5 | serial).int(values.len() as i32);
                for value in values {
                    w.int(*value);
                }
            }
            StuffValues::HighScore(high_score) => {
                w.int(6).str(&self.state).int(high_score.score_type).int(high_score.clear_type);
                w.int(high_score.entries.len() as i32);
                for entry in &high_score.entries {
                    w.int(entry.score).int(entry.users.len() as i32);
                    for user in &entry.users {
                        w.str(user);
                    }
                }
            }
            StuffValues::Crackable { hits, target } => {
                w.int(7 | serial).str(&self.state).int(*hits).int(*target);
            }
        }
        if let Some((number, series)) = self.unique_serial.filter(|_| !matches!(self.values, StuffValues::HighScore(_))) {
            w.int(number).int(series);
        }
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
    pub expiry: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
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
        let (expiry, usage_policy, owner_id) = (r.int()?, r.int()?, r.int()?);
        let static_class = if type_id < 0 { Some(r.string()?) } else { None };
        Ok(Self {
            id,
            type_id,
            x,
            y,
            direction: (direction % 8) * 45,
            z,
            size_z,
            extra,
            data,
            expiry,
            usage_policy,
            owner_id,
            owner_name: String::new(),
            static_class,
        })
    }

    pub fn parse_added(r: &mut Reader) -> WireResult<Self> {
        let mut object = Self::parse(r)?;
        object.owner_name = r.string()?;
        Ok(object)
    }
}

pub(crate) fn owners(r: &mut Reader) -> WireResult<Vec<(i32, String)>> {
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        out.push((r.int()?, r.string()?));
    }
    Ok(out)
}

fn owner_name(owners: &[(i32, String)], id: i32) -> String {
    owners.iter().find(|(o, _)| *o == id).map(|(_, n)| n.clone()).unwrap_or_default()
}

pub fn parse_objects(r: &mut Reader) -> WireResult<Vec<FloorObject>> {
    let owners = owners(r)?;
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        let mut object = FloorObject::parse(r)?;
        object.owner_name = owner_name(&owners, object.owner_id);
        out.push(object);
    }
    Ok(out)
}

pub fn parse_object_remove(r: &mut Reader) -> WireResult<i32> {
    Ok(r.str()?.trim().parse().unwrap_or(0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectRemove {
    pub id: i32,
    pub expired: bool,
    pub picker_id: i32,
    pub delay_ms: i32,
    pub by_invisible_furni_manager: bool,
}

impl ObjectRemove {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: parse_object_remove(r)?,
            expired: r.bool()?,
            picker_id: r.int()?,
            delay_ms: r.int()?,
            by_invisible_furni_manager: r.bool()?,
        })
    }
}

pub fn parse_object_data_update(r: &mut Reader) -> WireResult<(i32, StuffData)> {
    let id = r.str()?.trim().parse().unwrap_or(0);
    Ok((id, StuffData::parse(r)?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OneWayDoorStatus {
    pub id: i32,
    pub status: i32,
}

impl OneWayDoorStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, status: r.int()? })
    }

    pub fn data(&self) -> StuffData {
        StuffData { state: self.status.to_string(), ..StuffData::default() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallItem {
    pub id: i32,
    pub type_id: i32,
    pub location: String,
    pub data: String,
    pub expiry: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
}

impl WallItem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let id = r.str()?.trim().parse().unwrap_or(0);
        let type_id = r.int()?;
        let location = r.string()?;
        let data = r.string()?;
        let (expiry, usage_policy, owner_id) = (r.int()?, r.int()?, r.int()?);
        Ok(Self { id, type_id, location, data, expiry, usage_policy, owner_id, owner_name: String::new() })
    }

    pub fn parse_added(r: &mut Reader) -> WireResult<Self> {
        let mut item = Self::parse(r)?;
        item.owner_name = r.string()?;
        Ok(item)
    }
}

pub fn parse_wall_items(r: &mut Reader) -> WireResult<Vec<WallItem>> {
    let owners = owners(r)?;
    let n = r.int()?.max(0) as usize;
    let mut out = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        let mut item = WallItem::parse(r)?;
        item.owner_name = owner_name(&owners, item.owner_id);
        out.push(item);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FurnitureAliases {
    pub aliases: Vec<(String, String)>,
}

impl FurnitureAliases {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let n = r.int()?.max(0) as usize;
        let mut aliases = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            aliases.push((r.string()?, r.string()?));
        }
        Ok(Self { aliases })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecolorUpdate {
    pub furni_ids: Vec<i32>,
    pub red: i16,
    pub green: i16,
    pub blue: i16,
}

impl RecolorUpdate {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let furni_ids = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { furni_ids, red: r.short()?, green: r.short()?, blue: r.short()? })
    }
}

pub fn parse_furni_recolor_update(r: &mut Reader) -> WireResult<Vec<RecolorUpdate>> {
    (0..r.int()?.max(0)).map(|_| RecolorUpdate::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    pub id: i32,
    pub source: (i32, i32, f64),
    pub target: (i32, i32, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlideObjectBundle {
    pub roller_id: i32,
    pub objects: Vec<Slide>,
    pub avatar: Option<(Slide, super::MoveType)>,
}

impl SlideObjectBundle {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (x, y, target_x, target_y) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let slide = |r: &mut Reader, id: i32| -> WireResult<Slide> {
            Ok(Slide { id, source: (x, y, float(&r.str()?)), target: (target_x, target_y, float(&r.str()?)) })
        };
        let count = r.int()?.max(0);
        let mut objects = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let id = r.int()?;
            objects.push(slide(r, id)?);
        }
        let roller_id = r.int()?;
        if r.remaining() == 0 {
            return Ok(Self { roller_id, objects, avatar: None });
        }
        let avatar = match r.int()? {
            kind @ (1 | 2) => {
                let id = r.int()?;
                let move_type = if kind == 1 { super::MoveType::Move } else { super::MoveType::Slide };
                Some((slide(r, id)?, move_type))
            }
            _ => None,
        };
        Ok(Self { roller_id, objects, avatar })
    }
}

#[cfg(test)]
mod slide_tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn slides_carry_their_objects_roller_and_avatar() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(3).int(4).int(3).int(5).int(1).int(70).str("0.5").str("1.0").int(9).int(2).int(12).str("1.0").str("1.5");
        w.finish();
        let bundle = SlideObjectBundle::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(bundle.roller_id, 9);
        assert_eq!(bundle.objects, vec![Slide { id: 70, source: (3, 4, 0.5), target: (3, 5, 1.0) }]);
        let (avatar, kind) = bundle.avatar.unwrap();
        assert_eq!((avatar, kind), (Slide { id: 12, source: (3, 4, 1.0), target: (3, 5, 1.5) }, crate::messages::MoveType::Slide));
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(0).int(0).int(1).int(0).int(0).int(9);
        w.finish();
        assert_eq!(SlideObjectBundle::parse(&mut Reader::new(&out[6..])).unwrap().avatar, None);
    }
}

#[cfg(test)]
mod recolor_tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn recolor_updates_carry_their_furni_and_signed_channels() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(2).int(2).int(10).int(11).short(255).short(128).short(0).int(0).short(-1).short(300).short(7);
        w.finish();
        let updates = parse_furni_recolor_update(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(updates[0], RecolorUpdate { furni_ids: vec![10, 11], red: 255, green: 128, blue: 0 });
        assert_eq!(updates[1], RecolorUpdate { furni_ids: vec![], red: -1, green: 300, blue: 7 });
    }
}

#[cfg(test)]
mod one_way_door_tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn the_status_becomes_the_door_state_with_empty_legacy_data() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(77).int(1);
        w.finish();
        let status = OneWayDoorStatus::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(status, OneWayDoorStatus { id: 77, status: 1 });
        let data = status.data();
        assert_eq!((data.state_number(), data.values), (1, StuffValues::Legacy));
    }
}

#[cfg(test)]
mod high_score_tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn keeps_the_score_and_clear_types_and_every_entry() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(6).str("1").int(3).int(2).int(2).int(95).int(2).str("Alma").str("Nico").int(40).int(0);
        w.finish();
        let data = StuffData::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(data.state_number(), 1);
        let StuffValues::HighScore(table) = data.values else { panic!("not a high score table") };
        assert_eq!((table.score_type, table.clear_type), (3, 2));
        assert_eq!(table.entries[0], HighScoreEntry { score: 95, users: vec!["Alma".into(), "Nico".into()] });
        assert_eq!(table.entries[1], HighScoreEntry { score: 40, users: Vec::new() });
    }
}
