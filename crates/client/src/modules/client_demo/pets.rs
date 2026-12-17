use proto::messages::{BotData, PetData, PetFigure, PetInventoryFragment, PetRoom, write_bot_inventory};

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

    pub fn place_pet(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(pet) = self.pets.iter_mut().find(|p| p.id == id && p.room.is_none()) else { return Ok(()) };
        pet.room = Some(PetRoom { id: DEMO_ROOM, name: String::new(), description: String::new() });
        out.send("PetRemovedFromInventory", |w| {
            w.int(id);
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
