use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{BredSeed, BreedingPet, ConfirmBreedingRequest, PetBreedingResult, PetInfo, RarityCategory, WiredEnvironment};
use proto::wire::{Reader, Writer};

use super::room::{DemoRoom, Furni, Sink};
use super::stock::Stocked;

pub const PETS: &str = "demo.pets";
const NEST_COMMAND: &str = ":nest";
const BORN_COMMAND: &str = ":born";
const LOST_COMMAND: &str = ":lost";
const ASKED_COMMAND: &str = ":asked";
const REFUSED_NAME: &str = "Bad";
const HOLIDAY_CREDITS: i32 = 5;
const FIRST_STOCK: i32 = 6500;
const AWAY: i32 = -100;
const GROWN: i32 = 7;
const DAY: i32 = 86_400;
const SEED: &str = "mnstr_seed";
const BRED_SEED: i32 = 6600;
const ACCEPT: i32 = 2;
const START: i32 = 0;
const REQUEST: i32 = 3;
const SPEECH: i32 = 2;
const PLANTS: [Plant; 6] = [
    Plant {
        id: 321,
        name: "Thistle",
        figure: "16 0 FFFFFF 0",
        index: 21,
        at: (5, 3),
        owner: (1, "Demo"),
        level: GROWN,
        rarity: 2,
        state: State::Fertile,
    },
    Plant {
        id: 322,
        name: "Clover",
        figure: "16 4 FFFFFF 0",
        index: 22,
        at: (8, 3),
        owner: (1, "Demo"),
        level: GROWN,
        rarity: 5,
        state: State::Fertile,
    },
    Plant {
        id: 323,
        name: "Fern",
        figure: "16 7 FFFFFF 0",
        index: 23,
        at: (11, 6),
        owner: (2, "Alma"),
        level: GROWN,
        rarity: 7,
        state: State::Fertile,
    },
    Plant {
        id: 324,
        name: "Sprout",
        figure: "16 2 FFFFFF 0",
        index: 24,
        at: (5, 6),
        owner: (1, "Demo"),
        level: 3,
        rarity: 1,
        state: State::Growing,
    },
    Plant {
        id: 325,
        name: "Wilty",
        figure: "16 5 FFFFFF 0",
        index: 25,
        at: (8, 6),
        owner: (1, "Demo"),
        level: GROWN,
        rarity: 3,
        state: State::Withered,
    },
    Plant {
        id: 326,
        name: "Basil",
        figure: "16 3 FFFFFF 0",
        index: 26,
        at: (11, 10),
        owner: (1, "Demo"),
        level: GROWN,
        rarity: 4,
        state: State::Bred,
    },
];
const FURNI: [(&str, i32, i32); 7] = [
    ("horse_dye_13", 5, 9),
    ("horse_saddle2", 6, 9),
    ("horse_hairstyle_1", 7, 9),
    ("mnstr_revival", 5, 10),
    ("mnstr_fert", 6, 10),
    ("mnstr_rebreed", 7, 10),
    (SEED, 9, 10),
];
const STOCK: [&str; 3] = ["horse_dye_05", "horse_saddle1", "mnstr_revival"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Fertile,
    Bred,
    Growing,
    Withered,
}

struct Plant {
    id: i32,
    name: &'static str,
    figure: &'static str,
    index: i32,
    at: (i32, i32),
    owner: (i32, &'static str),
    level: i32,
    rarity: i32,
    state: State,
}

impl Plant {
    fn posture(&self) -> String {
        match self.state {
            State::Fertile | State::Bred => "std".into(),
            State::Growing => format!("grw{}", self.level),
            State::Withered => "rip".into(),
        }
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.id).str(self.name).str("").str(self.figure).int(self.index).int(self.at.0).int(self.at.1).str("0.0").int(2).int(2);
        w.int(0).int(self.owner.0).str(self.owner.1).int(self.rarity).bool(false).bool(false);
        w.bool(self.state == State::Fertile)
            .bool(false)
            .bool(self.state == State::Withered)
            .bool(true)
            .int(self.level)
            .str(&self.posture());
    }

    fn info(&self) -> PetInfo {
        PetInfo {
            pet_id: self.id,
            name: self.name.into(),
            level: self.level,
            max_level: GROWN,
            energy: 60,
            max_energy: 100,
            owner_id: self.owner.0,
            owner_name: self.owner.1.into(),
            age: 9,
            can_breed: self.state == State::Fertile,
            can_revive: self.state == State::Withered,
            rarity_level: self.rarity,
            max_well_being_seconds: 3 * DAY,
            remaining_well_being_seconds: if self.state == State::Withered { 0 } else { 2 * DAY },
            remaining_growing_seconds: if self.state == State::Growing { DAY + 3725 } else { 0 },
            has_breeding_permission: true,
            ..PetInfo::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DemoGarden {
    planted: bool,
    seed: i32,
}

fn plant(id: i32) -> Option<&'static Plant> {
    PLANTS.iter().find(|plant| plant.id == id)
}

fn accepted(out: &mut impl Sink, event: &str, pet_id: i32, success: bool) -> Result<(), String> {
    out.send(event, |w| {
        w.int(pet_id).bool(success);
    })
}

fn moved(out: &mut impl Sink, index: i32, (x, y): (i32, i32), direction: i32) -> Result<(), String> {
    out.send("UserUpdate", |w| {
        w.int(1).int(index).int(x).int(y).str("0.0").int(direction).int(direction).int(0).str("/").int(0);
    })
}

impl DemoRoom {
    pub fn with_garden(mut self, furnidata: &Furnidata) -> Self {
        self.furni.iter_mut().for_each(|furni| furni.x = AWAY);
        let find = |class: &str| furnidata.find_floor(class);
        let placed = FURNI.iter().filter_map(|&(class, x, y)| Some(Furni::of(find(class)?, x, y, 0.0, 0, "0")));
        self.furni.extend(placed);
        let kinds: Vec<&FurniType> = STOCK.iter().filter_map(|class| find(class)).collect();
        let stocked = kinds.into_iter().zip(FIRST_STOCK..).map(|(kind, id)| Stocked { id, kind: kind.clone(), wall: false, guild: false });
        self.stock.extend(stocked);
        self.garden = DemoGarden { planted: true, seed: find(SEED).map_or(0, |kind| kind.id) };
        self
    }
}

impl DemoGarden {
    pub fn enter(&self, out: &mut impl Sink) -> Result<(), String> {
        if !self.planted {
            return Ok(());
        }
        out.send("WiredEnvironment", |w| WiredEnvironment::default().write(w))?;
        out.send("Users", |w| {
            w.int(PLANTS.len() as i32);
            PLANTS.iter().for_each(|plant| plant.write(w));
        })
    }

    fn seeds(&self, first: (i32, &str), second: (i32, &str)) -> PetBreedingResult {
        let seed = |stuff_id: i32, owner: (i32, &str), rarity_level: i32| BredSeed {
            stuff_id,
            class_id: self.seed,
            product_code: SEED.into(),
            user_id: owner.0,
            user_name: owner.1.into(),
            rarity_level,
            has_mutation: rarity_level > GROWN,
        };
        PetBreedingResult { seeds: [seed(BRED_SEED, first, 4), seed(BRED_SEED + 1, second, 8)] }
    }

    fn breed(&self, out: &mut impl Sink, state: i32, ids: (i32, i32)) -> Result<(), String> {
        let (Some(first), Some(second)) = (plant(ids.0), plant(ids.1)) else { return Ok(()) };
        let agreed = state == ACCEPT || (state == START && first.owner == second.owner);
        if agreed {
            out.send("PetBreedingResult", |w| self.seeds(first.owner, second.owner).write(w))?;
        }
        Ok(())
    }

    pub fn handle(&self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<bool, String> {
        let mut number = || r.int().unwrap_or(0);
        match name {
            "GetPetInfo" => {
                let Some(plant) = plant(number()).filter(|_| self.planted) else { return Ok(false) };
                out.send("PetInfo", |w| plant.info().write(w))?;
            }
            "BreedPets" => {
                let (state, first, second) = (number(), number(), number());
                self.breed(out, state, (first, second))?;
            }
            "CustomizePetWithFurni" => {
                let (furni_id, pet_id) = (number(), number());
                room.pickup(out, furni_id)?;
                if plant(pet_id).is_some() {
                    out.send("PetSupplementedNotification", |w| {
                        w.int(pet_id).int(1).int(ACCEPT);
                    })?;
                }
            }
            "MovePet" => {
                let (id, x, y, direction) = (number(), number(), number(), number());
                if let Some(plant) = plant(id) {
                    moved(out, plant.index, (x, y), direction)?;
                }
            }
            "MoveEntityInFlat" => {
                let (index, x, y, direction) = (number(), number(), number(), number());
                moved(out, index, (x, y), direction)?;
            }
            "RenamePet" => {
                let id = number();
                accepted(out, "RenamePetResult", id, r.string().is_ok_and(|name| name != REFUSED_NAME))?;
            }
            "ConfirmPetBreeding" => {
                let nest = number();
                let invalid = r.string().is_ok_and(|name| name == REFUSED_NAME);
                out.send("ConfirmBreedingResult", |w| {
                    w.int(nest).int(if invalid { 3 } else { 0 });
                })?;
            }
            "GetPetHolidayCreditValue" => out.send("PetHolidayCreditValue", |w| {
                w.int(HOLIDAY_CREDITS);
            })?,
            "SendPetToHoliday" => accepted(out, "SendPetToHolidayResult", number(), true)?,
            "GetBotCommandConfigurationData" => {
                let (bot_id, skill) = (number(), number());
                let data = if skill == SPEECH { "Welcome!\rTake a seat;#;true;#;10;#;false" } else { "Helper" };
                out.send("BotCommandConfiguration", |w| {
                    w.int(bot_id).int(skill).str(data);
                })?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn command(&self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let pet = |pet_id: i32, name: &str, level: i32| BreedingPet {
            pet_id,
            name: name.into(),
            level,
            figure: "0 3 F2C779".into(),
            owner: "Demo".into(),
        };
        match text.trim() {
            NEST_COMMAND => {
                let breeds = [vec![1, 2, 3, 4], vec![5, 6, 7], vec![8, 9], vec![10]];
                let rarity_categories =
                    [70, 20, 8, 2].into_iter().zip(breeds).map(|(chance, breeds)| RarityCategory { chance, breeds }).collect();
                let pets = [pet(311, "Nugget", 5), pet(312, "Mochi", 3)];
                let request = ConfirmBreedingRequest { nest_id: 1, pets, rarity_categories, result_pet_type: 0 };
                out.send("ConfirmBreedingRequest", |w| request.write(w))?;
            }
            BORN_COMMAND => out.send("NestBreedingSuccess", |w| {
                w.int(311).int(2);
            })?,
            LOST_COMMAND => out.send("PetBreedingResult", |w| self.seeds((2, "Alma"), (3, "Ruth")).write(w))?,
            ASKED_COMMAND => out.send("PetBreeding", |w| {
                w.int(REQUEST).int(321).int(323);
            })?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sent(Vec<String>);

    impl Sink for Sent {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut buf = Vec::new();
            let mut w = Writer::begin(&mut buf, 0);
            body(&mut w);
            w.finish();
            self.0.push(name.into());
            Ok(())
        }
    }

    #[test]
    fn plants_of_two_owners_only_breed_once_agreed() {
        let garden = DemoGarden { planted: true, seed: 1 };
        let sent = |state, ids| {
            let mut out = Sent::default();
            garden.breed(&mut out, state, ids).unwrap();
            out.0
        };
        assert_eq!(sent(START, (321, 322)), ["PetBreedingResult"]);
        assert!(sent(START, (321, 323)).is_empty());
        assert_eq!(sent(ACCEPT, (321, 323)), ["PetBreedingResult"]);
    }
}
