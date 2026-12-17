use crate::wire::{Reader, WireResult, Writer};

const NO_ROOM: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetCustomPart {
    pub layer_id: i32,
    pub part_id: i32,
    pub palette_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetFigure {
    pub type_id: i32,
    pub palette_id: i32,
    pub color: String,
    pub breed_id: i32,
    pub custom_parts: Vec<PetCustomPart>,
}

impl PetFigure {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (type_id, palette_id, color, breed_id) = (r.int()?, r.int()?, r.string()?, r.int()?);
        let custom_parts = (0..r.int()?.max(0))
            .map(|_| Ok(PetCustomPart { layer_id: r.int()?, part_id: r.int()?, palette_id: r.int()? }))
            .collect::<WireResult<_>>()?;
        Ok(Self { type_id, palette_id, color, breed_id, custom_parts })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.type_id).int(self.palette_id).str(&self.color).int(self.breed_id).int(self.custom_parts.len() as i32);
        for p in &self.custom_parts {
            w.int(p.layer_id).int(p.part_id).int(p.palette_id);
        }
    }

    pub fn figure_string(&self) -> String {
        let mut s = format!("{} {} {} {}", self.type_id, self.palette_id, self.color, self.custom_parts.len());
        for p in &self.custom_parts {
            s.push_str(&format!(" {} {} {}", p.layer_id, p.part_id, p.palette_id));
        }
        s
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetRoom {
    pub id: i32,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetData {
    pub id: i32,
    pub name: String,
    pub figure: PetFigure,
    pub level: i32,
    pub rarity_level: i32,
    pub room: Option<PetRoom>,
}

impl PetData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, figure, level, rarity_level) = (r.int()?, r.string()?, PetFigure::parse(r)?, r.int()?, r.int()?);
        let room_id = r.int()?;
        let room = if room_id != NO_ROOM { Some(PetRoom { id: room_id, name: r.string()?, description: r.string()? }) } else { None };
        Ok(Self { id, name, figure, level, rarity_level, room })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name);
        self.figure.write(w);
        w.int(self.level).int(self.rarity_level);
        match &self.room {
            Some(room) => {
                w.int(room.id).str(&room.name).str(&room.description);
            }
            None => {
                w.int(NO_ROOM);
            }
        }
    }

    pub fn type_id(&self) -> i32 {
        self.figure.type_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetInventoryFragment {
    pub total: i32,
    pub index: i32,
    pub pets: Vec<PetData>,
}

impl PetInventoryFragment {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (total, index) = (r.int()?, r.int()?);
        let pets = (0..r.int()?.max(0)).map(|_| PetData::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { total, index, pets })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.total).int(self.index).int(self.pets.len() as i32);
        for p in &self.pets {
            p.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetAdded {
    pub pet: PetData,
    pub open_inventory: bool,
}

impl PetAdded {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet: PetData::parse(r)?, open_inventory: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotData {
    pub id: i32,
    pub name: String,
    pub motto: String,
    pub gender: String,
    pub figure: String,
}

impl BotData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, name: r.string()?, motto: r.string()?, gender: r.string()?, figure: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).str(&self.motto).str(&self.gender).str(&self.figure);
    }
}

pub fn parse_bot_inventory(r: &mut Reader) -> WireResult<Vec<BotData>> {
    (0..r.int()?.max(0)).map(|_| BotData::parse(r)).collect()
}

pub fn write_bot_inventory(w: &mut Writer, bots: &[BotData]) {
    w.int(bots.len() as i32);
    for b in bots {
        b.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotAdded {
    pub bot: BotData,
    pub open_inventory: bool,
}

impl BotAdded {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { bot: BotData::parse(r)?, open_inventory: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetFigureUpdate {
    pub room_index: i32,
    pub pet_id: i32,
    pub figure: PetFigure,
    pub has_saddle: bool,
    pub riding: bool,
}

impl PetFigureUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (room_index, pet_id, figure) = (r.int()?, r.int()?, PetFigure::parse(r)?);
        Ok(Self { room_index, pet_id, figure, has_saddle: r.bool()?, riding: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetExperience {
    pub pet_id: i32,
    pub room_index: i32,
    pub gained: i32,
}

impl PetExperience {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet_id: r.int()?, room_index: r.int()?, gained: r.int()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn pet(id: i32, room: Option<PetRoom>) -> PetData {
        PetData {
            id,
            name: "Biscuit".into(),
            figure: PetFigure {
                type_id: 15,
                palette_id: 2,
                color: "FFAA00".into(),
                breed_id: 0,
                custom_parts: vec![PetCustomPart { layer_id: 2, part_id: 4, palette_id: 1 }],
            },
            level: 3,
            rarity_level: -1,
            room,
        }
    }

    #[test]
    fn pet_inventory_round_trips_with_and_without_room() {
        let fragment = PetInventoryFragment {
            total: 1,
            index: 0,
            pets: vec![pet(7, None), pet(8, Some(PetRoom { id: 40, name: "Barn".into(), description: String::new() }))],
        };
        let bytes = body(|w| fragment.write(w));
        assert_eq!(PetInventoryFragment::parse(&mut Reader::new(&bytes)).unwrap(), fragment);
        assert_eq!(fragment.pets[0].figure.figure_string(), "15 2 FFAA00 1 2 4 1");
    }

    #[test]
    fn bot_inventory_round_trips() {
        let bots = vec![BotData { id: 3, name: "Robo".into(), motto: "Beep".into(), gender: "M".into(), figure: "hd-180-1".into() }];
        let bytes = body(|w| write_bot_inventory(w, &bots));
        assert_eq!(parse_bot_inventory(&mut Reader::new(&bytes)).unwrap(), bots);
    }
}
