use proto::messages::{BotData, PetCommands, PetData, PetFigure, PetInfo, PetInventoryFragment, PetRoom, write_bot_inventory};

use super::room::Sink;

const DEMO_ROOM: i32 = 1;
const PETS: [(i32, &str, i32, i32, &str, i32, i32); 5] = [
    (301, "Biscuit", 0, 3, "F2C779", 4, -1),
    (302, "Pepper", 1, 1, "8C8C8C", 2, -1),
    (303, "Thistle", 16, 0, "FFFFFF", 7, 2),
    (304, "Sprout", 16, 2, "FFFFFF", 3, 4),
    (305, "Comet", 15, 5, "C49A6C", 9, -1),
];
const BOTS: [(i32, &str, &str, &str, &str); 3] = [
    (401, "Tinker", "Fixing things", "M", "hr-893-45.hd-180-2.ch-215-66.lg-275-82.sh-290-80"),
    (402, "Marla", "Welcome in!", "F", "hr-515-33.hd-600-1.ch-635-70.lg-716-66-62.sh-735-68"),
    (403, "Pixel", "Beep boop", "M", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62"),
];

struct RoomPetSpec {
    id: i32,
    name: &'static str,
    figure: &'static str,
    index: i32,
    at: (i32, i32),
    dir: i32,
    status: &'static str,
    owner: (i32, &'static str),
    level: i32,
    saddle: bool,
}

pub fn room_pets() -> impl Iterator<Item = i32> {
    ROOM_PETS.iter().map(|pet| pet.index)
}

const OWN_INDEX: i32 = 0;
const RIDING_EFFECT: i32 = 77;

const ROOM_PETS: [RoomPetSpec; 3] = [
    RoomPetSpec { id: 311, name: "Nugget", figure: "0 3 F2C779", index: 3, at: (6, 7), dir: 2, status: "/sit 0.0/", owner: (1, "Demo"), level: 5, saddle: false },
    RoomPetSpec { id: 312, name: "Mochi", figure: "1 1 8C8C8C", index: 4, at: (11, 8), dir: 2, status: "/", owner: (2, "Juniper"), level: 3, saddle: false },
    RoomPetSpec { id: 313, name: "Blaze", figure: "15 5 C49A6C", index: 7, at: (10, 9), dir: 2, status: "/", owner: (1, "Demo"), level: 8, saddle: true },
];

pub fn mount(out: &mut impl Sink, id: i32, mount: bool) -> Result<(), String> {
    let Some(p) = ROOM_PETS.iter().find(|p| p.id == id && p.saddle) else { return Ok(()) };
    if mount {
        out.send("UserUpdate", |w| {
            w.int(1).int(OWN_INDEX).int(p.at.0).int(p.at.1).str("0.0").int(p.dir).int(p.dir).int(0).str("/").int(0);
        })?;
    }
    out.send("AvatarEffect", |w| {
        w.int(OWN_INDEX).int(if mount { RIDING_EFFECT } else { 0 }).int(0);
    })?;
    let mut parts = p.figure.split(' ');
    let (type_id, palette, color) = (parts.next().unwrap_or("0"), parts.next().unwrap_or("0"), parts.next().unwrap_or(""));
    out.send("PetFigureUpdate", |w| {
        w.int(p.index).int(p.id).int(type_id.parse().unwrap_or(0)).int(palette.parse().unwrap_or(0)).str(color).int(0).int(0);
        w.bool(true).bool(mount);
    })
}

pub fn pet_info(out: &mut impl Sink, id: i32) -> Result<(), String> {
    let Some(p) = ROOM_PETS.iter().find(|p| p.id == id) else { return Ok(()) };
    let info = PetInfo {
        pet_id: p.id,
        name: p.name.into(),
        level: p.level,
        max_level: 20,
        experience: 120,
        experience_required: 300,
        energy: 64,
        max_energy: 100,
        nutrition: 80,
        max_nutrition: 100,
        respect: 4,
        owner_id: p.owner.0,
        age: 12,
        owner_name: p.owner.1.into(),
        skill_thresholds: vec![1, 2, 5, 8, 12],
        rarity_level: -1,
        has_free_saddle: p.saddle,
        ..Default::default()
    };
    out.send("PetInfo", |w| info.write(w))
}

pub fn enter_room(out: &mut impl Sink) -> Result<(), String> {
    out.send("Users", |w| {
        w.int(ROOM_PETS.len() as i32);
        for p in &ROOM_PETS {
            w.int(p.id).str(p.name).str("").str(p.figure).int(p.index).int(p.at.0).int(p.at.1).str("0.0").int(p.dir).int(2);
            w.int(0).int(p.owner.0).str(p.owner.1).int(0).bool(p.saddle).bool(false).bool(false).bool(false).bool(false).bool(false).int(p.level).str("");
        }
    })?;
    out.send("UserUpdate", |w| {
        w.int(ROOM_PETS.len() as i32);
        for p in &ROOM_PETS {
            w.int(p.index).int(p.at.0).int(p.at.1).str("0.0").int(p.dir).int(p.dir).int(0).str(p.status).int(0);
        }
    })
}

pub fn respect(out: &mut impl Sink, id: i32) -> Result<(), String> {
    let Some(p) = ROOM_PETS.iter().find(|p| p.id == id) else { return Ok(()) };
    out.send("PetExperience", |w| {
        w.int(p.id).int(p.index).int(10);
    })
}

pub fn pet_commands(out: &mut impl Sink, id: i32) -> Result<(), String> {
    let commands = PetCommands { pet_id: id, all: vec![0, 1, 2, 3, 4, 5, 6, 7, 46], enabled: vec![0, 1, 2, 3, 46] };
    out.send("PetCommands", |w| commands.write(w))
}

#[derive(Clone)]
pub struct DemoPets {
    pets: Vec<PetData>,
    bots: Vec<BotData>,
}

impl Default for DemoPets {
    fn default() -> Self {
        let pets = PETS
            .iter()
            .map(|&(id, name, type_id, palette_id, color, level, rarity_level)| PetData {
                id,
                name: name.into(),
                figure: PetFigure { type_id, palette_id, color: color.into(), breed_id: 0, custom_parts: Vec::new() },
                level,
                rarity_level,
                room: None,
            })
            .collect();
        let bots = BOTS
            .iter()
            .map(|&(id, name, motto, gender, figure)| BotData {
                id,
                name: name.into(),
                motto: motto.into(),
                gender: gender.into(),
                figure: figure.into(),
            })
            .collect();
        Self { pets, bots }
    }
}

impl DemoPets {
    pub fn send_pets(&self, out: &mut impl Sink) -> Result<(), String> {
        let fragment = PetInventoryFragment { total: 1, index: 0, pets: self.pets.clone() };
        out.send("PetInventory", |w| fragment.write(w))
    }

    pub fn send_bots(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("BotInventory", |w| write_bot_inventory(w, &self.bots))
    }

    pub fn place_pet(&mut self, out: &mut impl Sink, id: i32, at: (i32, i32)) -> Result<(), String> {
        let Some(pet) = self.pets.iter_mut().find(|p| p.id == id && p.room.is_none()) else { return Ok(()) };
        pet.room = Some(PetRoom { id: DEMO_ROOM, name: String::new(), description: String::new() });
        let (name, figure, level) = (pet.name.clone(), pet.figure.figure_string(), pet.level);
        out.send("PetRemovedFromInventory", |w| {
            w.int(id);
        })?;
        out.send("Users", |w| {
            w.int(1).int(id).str(&name).str("").str(&figure).int(id).int(at.0).int(at.1).str("0.0").int(2).int(2);
            w.int(0).int(1).str("Demo").int(0).bool(false).bool(false).bool(false).bool(false).bool(false).bool(false).int(level).str("");
        })
    }

    pub fn place_bot(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        if !self.bots.iter().any(|b| b.id == id) {
            return Ok(());
        }
        self.bots.retain(|b| b.id != id);
        out.send("BotRemovedFromInventory", |w| {
            w.int(id);
        })
    }
}
