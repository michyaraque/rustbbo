use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{
    CreditFurniRedeem, GotMysteryBoxPrize, MysteryBoxKeys, OpenPetPackage, OpenPetPackageRequested, OpenPetPackageResult, PetData,
    PetFigure, PetNameStatus, PetReceived, PresentOpen, PresentOpened, ProductKind, StuffValues,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};
use super::special::Stuff;

pub const GIFTS: &str = "demo.gifts";
pub const HANDLED: [&str; 5] = ["PresentOpen", "OpenPetPackage", "CreditFurniRedeem", "MysteryBoxWaitingCanceled", "RemovePetFromFlat"];

const SENDER: &str = "Alma";
const SENDER_FIGURE: &str = "hr-515-33.hd-600-1.ch-635-70.lg-716-66-62.sh-735-68";
const MESSAGE: &str = "Happy birthday! I hope you like it.\rSee you at the party tonight.";
const UNWRAP_MS: i32 = 3000;
const AWAY: i32 = -100;
const FIRST_FURNI: i32 = 1000;
const PET_ID: i32 = 9100;
const PET_NAME_LENGTH: usize = 3;
const SOUTH: i32 = 4;
const SURFACE: &str = "landscape";
const FIRST_ITEM: i32 = 7000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    Sample,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wrapping {
    Plain,
    Named,
    Staff,
    StaffNamed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inside {
    Placed(&'static str),
    Stored(&'static str),
    Hung(&'static str),
    Surface,
    Club,
    Credits,
    Pet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Openable {
    Present(Wrapping, Inside),
    Recycled(Inside),
    Credit,
    PetPackage,
    MysteryBox,
    Crackable,
}

struct Placement {
    class: &'static str,
    at: (i32, i32),
    extra: i32,
    openable: Openable,
}

const fn present(class: &'static str, at: (i32, i32), extra: i32, wrapping: Wrapping, inside: Inside) -> Placement {
    Placement { class, at, extra, openable: Openable::Present(wrapping, inside) }
}

const fn openable(class: &'static str, at: (i32, i32), openable: Openable) -> Placement {
    Placement { class, at, extra: 0, openable }
}

const DEFAULT: [Placement; 1] = [present("present_wrap*2", (4, 8), 2003, Wrapping::Named, Inside::Placed("chair_norja*4"))];

const ALL: [Placement; 15] = [
    present("present_wrap*2", (5, 2), 2003, Wrapping::Named, Inside::Placed("chair_norja*4")),
    present("present_gen1", (7, 2), 0, Wrapping::Plain, Inside::Hung("wallmirror")),
    present("present_wrap*5", (4, 6), 1001, Wrapping::Staff, Inside::Club),
    present("present_wrap*7", (4, 3), 8010, Wrapping::StaffNamed, Inside::Pet),
    present("present_gen2", (5, 4), 0, Wrapping::Named, Inside::Stored("rare_dragonlamp*8")),
    present("present_gen5", (7, 4), 0, Wrapping::Named, Inside::Surface),
    present("present_gen3", (9, 4), 0, Wrapping::Named, Inside::Credits),
    openable("ecotron_box", (5, 6), Openable::Recycled(Inside::Stored("plant_big_cactus"))),
    openable("matic_box", (7, 6), Openable::Recycled(Inside::Stored("table_norja_med"))),
    openable("CF_50_goldbar", (9, 6), Openable::Credit),
    openable("CF_10_coin_gold", (10, 6), Openable::Credit),
    openable("petbox_epic", (11, 6), Openable::PetPackage),
    openable("mystery_box", (5, 8), Openable::MysteryBox),
    openable("testing_crackable", (7, 8), Openable::Crackable),
    openable("ny16_crackable", (10, 8), Openable::Crackable),
];

#[derive(Clone, Default)]
pub struct DemoPresents {
    furni: Vec<(i32, Openable)>,
    kinds: Vec<FurniType>,
    uses: usize,
    next_item: i32,
}

impl Inside {
    fn kind(self, furnidata: &Furnidata) -> Option<&FurniType> {
        match self {
            Self::Placed(class) | Self::Stored(class) => furnidata.find_floor(class),
            Self::Hung(class) => furnidata.find_wall(class),
            Self::Surface => furnidata.find_wall(SURFACE),
            Self::Club | Self::Credits | Self::Pet => None,
        }
    }
}

pub fn card_values(id: i32) -> StuffValues {
    let wrapping = [Wrapping::Named, Wrapping::StaffNamed, Wrapping::Staff][id as usize % 3];
    StuffValues::Map(card(wrapping))
}

fn data(wrapping: Wrapping) -> Stuff {
    Stuff::Map(card(wrapping))
}

fn card(wrapping: Wrapping) -> Vec<(String, String)> {
    let sender = matches!(wrapping, Wrapping::Named | Wrapping::StaffNamed);
    let trusted = matches!(wrapping, Wrapping::Staff | Wrapping::StaffNamed);
    let mut values = vec![("MESSAGE", MESSAGE), ("TRUSTED_SENDER", if trusted { "true" } else { "false" })];
    if sender {
        values.extend([("PURCHASER_NAME", SENDER), ("PURCHASER_FIGURE", SENDER_FIGURE)]);
    }
    values.into_iter().map(|(key, value)| (key.into(), value.into())).collect()
}

fn furni(furnidata: &Furnidata, placement: &Placement) -> Option<Furni> {
    let (x, y) = placement.at;
    let mut furni = Furni::of(furnidata.find_floor(placement.class)?, x, y, 0.0, SOUTH, "0");
    furni.extra = placement.extra;
    match placement.openable {
        Openable::Present(Wrapping::Plain, _) => furni.state = format!("!{MESSAGE}"),
        Openable::Present(wrapping, _) => furni.stuff = data(wrapping),
        Openable::Recycled(_) => furni.state = "21-12-2026".into(),
        Openable::Crackable => furni.stuff = Stuff::Crackable { hits: 3, target: 10 },
        Openable::Credit | Openable::PetPackage | Openable::MysteryBox => {}
    }
    Some(furni)
}

fn pet() -> PetFigure {
    PetFigure { type_id: 0, palette_id: 3, color: "FFFFFF".into(), breed_id: 0, custom_parts: Vec::new() }
}

fn opened(kind: ProductKind, class_id: i32, product_code: &str) -> PresentOpened {
    PresentOpened {
        placed_kind: kind.clone(),
        kind,
        class_id,
        product_code: product_code.into(),
        placed_item_id: 0,
        placed_in_room: false,
        pet_figure: String::new(),
    }
}

impl DemoRoom {
    pub fn with_presents(mut self, furnidata: &Furnidata, collection: Collection) -> Self {
        let placements: &[Placement] = match collection {
            Collection::Sample => &DEFAULT,
            Collection::Complete => {
                self.furni.iter_mut().for_each(|furni| furni.x = AWAY);
                &ALL
            }
        };
        for placement in placements {
            if let Some(furni) = furni(furnidata, placement) {
                self.furni.push(furni);
                self.presents.furni.push((FIRST_FURNI - 1 + self.furni.len() as i32, placement.openable));
            }
            if let Openable::Present(_, inside) | Openable::Recycled(inside) = placement.openable {
                self.presents.kinds.extend(inside.kind(furnidata).cloned());
            }
        }
        self.presents.next_item = FIRST_ITEM;
        self
    }

    fn unwrap_furni(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let mut delay = 0;
        if let Some(Stuff::Map(values)) = self.stuff_mut(id) {
            values.push(("state".into(), "1".into()));
            delay = UNWRAP_MS;
            self.send_data(out, id)?;
        }
        out.send("ObjectRemove", |w| {
            w.str(&id.to_string()).bool(false).int(1).int(delay).bool(false);
        })
    }

    fn add_furni(&mut self, out: &mut impl Sink, furni: Furni) -> Result<i32, String> {
        self.furni.push(furni);
        let index = self.furni.len() - 1;
        out.send("ObjectAdd", |w| {
            Self::object(w, index, &self.furni[index]);
            w.str("Demo");
        })?;
        Ok(FIRST_FURNI + index as i32)
    }
}

impl DemoPresents {
    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        let keys = MysteryBoxKeys { box_color: "purple".into(), key_color: "red".into() };
        out.send("MysteryBoxKeys", |w| keys.write(w))
    }

    fn openable(&self, id: i32) -> Option<Openable> {
        self.furni.iter().find(|(furni, _)| *furni == id).map(|(_, openable)| *openable)
    }

    fn kind(&self, class: &str) -> Option<FurniType> {
        self.kinds.iter().find(|kind| &*kind.classname == class).cloned()
    }

    pub fn use_furni(&mut self, out: &mut impl Sink, id: i32) -> Result<bool, String> {
        self.uses += 1;
        let first = self.uses % 2 == 1;
        match self.openable(id) {
            Some(Openable::PetPackage) => {
                let request = OpenPetPackageRequested { object_id: id, figure: first.then(pet) };
                out.send("OpenPetPackageRequested", |w| request.write(w))?;
            }
            Some(Openable::MysteryBox) if first => out.send("ShowMysteryBoxWait", |_| {})?,
            Some(Openable::MysteryBox) => {
                out.send("GotMysteryBoxPrize", |w| GotMysteryBoxPrize { kind: ProductKind::Effect, class_id: 9 }.write(w))?
            }
            Some(_) => {}
            None => return Ok(false),
        }
        Ok(true)
    }

    fn store(&mut self, out: &mut impl Sink, room: &mut DemoRoom, kind: &FurniType, wall: bool) -> Result<i32, String> {
        self.next_item += 1;
        let id = self.next_item;
        room.receive_as(out, kind, wall, if wall { id } else { -id })?;
        out.send("UnseenItems", |w| {
            w.int(1).int(1).int(1).int(id);
        })?;
        Ok(id)
    }

    fn open(&mut self, out: &mut impl Sink, room: &mut DemoRoom, id: i32) -> Result<(), String> {
        let Some(Openable::Present(_, inside) | Openable::Recycled(inside)) = self.openable(id) else { return Ok(()) };
        let at = room.position(id).unwrap_or(super::room::DOOR);
        room.unwrap_furni(out, id)?;
        let message = match inside {
            Inside::Placed(class) => {
                let Some(kind) = self.kind(class) else { return Ok(()) };
                let placed = room.add_furni(out, Furni::of(&kind, at.0, at.1, 0.0, SOUTH, "0"))?;
                PresentOpened { placed_item_id: placed, placed_in_room: true, ..opened(ProductKind::Floor, kind.id, class) }
            }
            Inside::Stored(class) => {
                let Some(kind) = self.kind(class) else { return Ok(()) };
                let stored = self.store(out, room, &kind, false)?;
                PresentOpened { placed_item_id: stored, ..opened(ProductKind::Floor, kind.id, class) }
            }
            Inside::Hung(class) => {
                let Some(kind) = self.kind(class) else { return Ok(()) };
                let stored = self.store(out, room, &kind, true)?;
                PresentOpened { placed_item_id: stored, ..opened(ProductKind::Wall, kind.id, class) }
            }
            Inside::Surface => opened(ProductKind::Wall, self.kind(SURFACE).map_or(0, |kind| kind.id), SURFACE),
            Inside::Club => opened(ProductKind::Club, 0, "hc"),
            Inside::Credits => opened(ProductKind::Currency, 0, "Credits"),
            Inside::Pet => {
                let figure = pet().figure_string();
                out.send("Users", |w| {
                    w.int(1).int(PET_ID).str("Biscuit").str("").str(&figure).int(PET_ID).int(at.0).int(at.1).str("0.0").int(2).int(2);
                    w.int(0)
                        .int(1)
                        .str("Demo")
                        .int(0)
                        .bool(false)
                        .bool(false)
                        .bool(false)
                        .bool(false)
                        .bool(false)
                        .bool(false)
                        .int(1)
                        .str("");
                })?;
                PresentOpened { placed_item_id: PET_ID, placed_in_room: true, pet_figure: figure, ..opened(ProductKind::Pet, 0, "a0 pet0") }
            }
        };
        out.send("PresentOpened", |w| message.write(w))
    }

    fn name_pet(out: &mut impl Sink, room: &mut DemoRoom, package: &OpenPetPackage) -> Result<(), String> {
        let short = package.name.chars().count() < PET_NAME_LENGTH;
        let status = if short { PetNameStatus::TooShort } else { PetNameStatus::Accepted };
        let info = if short { PET_NAME_LENGTH.to_string() } else { String::new() };
        let result = OpenPetPackageResult { object_id: package.object_id, status, info };
        out.send("OpenPetPackageResult", |w| result.write(w))?;
        if short {
            return Ok(());
        }
        let pet = PetData { id: PET_ID, name: package.name.clone(), figure: pet(), level: 1, rarity_level: 0, room: None };
        out.send("PetReceived", |w| PetReceived { bought_as_gift: true, pet }.write(w))?;
        room.pickup(out, package.object_id)
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "PresentOpen" => match PresentOpen::parse(r) {
                Ok(open) => self.open(out, room, open.object_id),
                Err(_) => Ok(()),
            },
            "OpenPetPackage" => OpenPetPackage::parse(r).map_or(Ok(()), |package| Self::name_pet(out, room, &package)),
            "CreditFurniRedeem" => CreditFurniRedeem::parse(r).map_or(Ok(()), |redeem| room.pickup(out, redeem.object_id)),
            "RemovePetFromFlat" => out.send("UserRemove", |w| {
                w.str(&PET_ID.to_string());
            }),
            _ => Ok(()),
        }
    }
}
