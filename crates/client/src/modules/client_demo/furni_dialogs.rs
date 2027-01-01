use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{
    ABOVE_STACK, AdjacentHeight, BadgeInfo, DimmerPreset, OpenMysteryTrophy, RecolorFurniture, RoomDimmerPresets, RoomDimmerSavePreset,
    SetAdjacentCustomStackingHeight, SetMannequinName, SetObjectData, SetRoomBackgroundColorData,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};
use super::special::{Stuff, TONER};

pub const DIALOGS: &str = "demo.furni_dialogs";
pub const HANDLED: [&str; 12] = [
    "SetObjectData",
    "RoomDimmerGetPresets",
    "RoomDimmerSavePreset",
    "RoomDimmerChangeState",
    "SetRoomBackgroundColorData",
    "SetCustomStackingHeight",
    "SetAdjacentCustomStackingHeight",
    "SetMannequinFigure",
    "SetMannequinName",
    "OpenMysteryTrophy",
    "RecolorFurniture",
    "GetBadgeInfo",
];

const VISITOR: &str = "visitor";
const ADVERT: (i32, i32) = (5, 9);
const ADVERT_IMAGE: &str = "https://images.habbo.com/c_images/client_static/frank1.png";
const RESOLUTION: &str = "ach_resolution_test";
const AWAY: i32 = -100;
const SOUTH: i32 = 4;
const EAST: i32 = 2;
const DIMMER: &str = "roomdimmer";
const MANNEQUIN: &str = "boutique_mannequin1";
const OUTFIT: &str = "ch-255-82.lg-3216-110.sh-3115-92-62.wa-2001-62";
const OWN_FIGURE: &str = "ch-3030-82.lg-275-1408.sh-295-62";
const TROPHY_DATA: &str = "Alma\t12-22-2026\tFirst place in the demo pixel race.\\rThank you for playing!";
const BADGE: [&str; 4] = ["2", "ACH_Login1", "Alma", "12-22-2026"];
const FURTHER_WALL_ID: i32 = 2000;
const STEP: f64 = 0.5;

const TROPHIES: [(&str, (i32, i32), i32); 5] = [
    ("prizetrophy*1", (4, 2), 0),
    ("prizetrophy*2", (5, 2), 0),
    ("prizetrophy*3", (6, 2), 0),
    ("prizetrophy_niko1", (7, 2), 10),
    ("prizetrophy_niko2", (8, 2), 20),
];

const COLORED: [((i32, i32), [&str; 3]); 3] =
    [((5, 8), ["255", "255", "255"]), ((6, 8), ["94", "170", "248"]), ((7, 8), ["255", "216", "55"])];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guest {
    Owner,
    Visitor,
}

#[derive(Clone)]
struct Kinds {
    dimmer: i32,
    toner: i32,
}

#[derive(Clone)]
pub struct DemoFurniDialogs {
    kinds: Option<Kinds>,
    presets: [DimmerPreset; 3],
    selected: i32,
    dimmer_on: bool,
    toner: [i32; 4],
}

impl Default for DemoFurniDialogs {
    fn default() -> Self {
        let preset = |id, effect, color, brightness| DimmerPreset { id, effect, color, brightness, keeps_furni_lights: false };
        Self {
            kinds: None,
            presets: [preset(1, 1, 0x74F5F5, 220), preset(2, 2, 0xE759DE, 160), preset(3, 1, 0x112233, 120)],
            selected: 1,
            dimmer_on: false,
            toner: [0, 140, 200, 90],
        }
    }
}

fn map(values: &[(&str, &str)]) -> Stuff {
    Stuff::Map(values.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect())
}

fn outfit(gender: &str, figure: &str, name: &str) -> Stuff {
    map(&[("GENDER", gender), ("FIGURE", figure), ("OUTFIT_NAME", name)])
}

fn placements(furnidata: &Furnidata, guest: Guest) -> Vec<Furni> {
    let place = |class: &str, (x, y): (i32, i32), dir: i32, stuff: Stuff| -> Option<Furni> {
        let mut furni = Furni::of(furnidata.find_floor(class)?, x, y, 0.0, dir, "0");
        furni.stuff = stuff;
        Some(furni)
    };
    let mut furni: Vec<Furni> = TROPHIES
        .iter()
        .filter_map(|&(class, at, extra)| {
            let mut trophy = place(class, at, SOUTH, Stuff::Legacy)?;
            (trophy.state, trophy.extra) = (TROPHY_DATA.into(), extra);
            Some(trophy)
        })
        .collect();
    furni.extend(place(
        "ads_mpu_160",
        ADVERT,
        SOUTH,
        map(&[("state", "0"), ("imageUrl", ADVERT_IMAGE), ("clickUrl", "navigator/goto/7"), ("offsetX", "0"), ("offsetY", "0"), ("offsetZ", "0")]),
    ));
    furni.extend(
        COLORED.iter().filter_map(|&(at, [r, g, b])| {
            place("bc_block_1_recolorable", at, SOUTH, map(&[("state", "0"), ("r", r), ("g", g), ("b", b)]))
        }),
    );
    furni.extend(
        [
            place(MANNEQUIN, (5, 5), EAST, outfit("M", OUTFIT, "Beach day")),
            place(MANNEQUIN, (7, 5), SOUTH, outfit(if guest == Guest::Visitor { "F" } else { "M" }, "ch-215-66.lg-270-79", "")),
            place("gift_mysterytrophy", (12, 6), SOUTH, Stuff::Legacy),
            place("tile_stackmagic", (10, 6), SOUTH, Stuff::Legacy),
            place("tile_walkmagic", (9, 10), SOUTH, Stuff::Legacy),
            place(RESOLUTION, (9, 7), SOUTH, Stuff::Strings(&["0"])),
            place(RESOLUTION, (10, 8), SOUTH, Stuff::Strings(&["3"])),
            place("badge_display", (9, 5), SOUTH, Stuff::Strings(&BADGE)),
            place(TONER, (11, 5), EAST, Stuff::Ints(&[0, 140, 200, 90])),
        ]
        .into_iter()
        .flatten(),
    );
    furni
}

impl DemoRoom {
    pub fn with_furni_dialogs(mut self, furnidata: &Furnidata, mode: &str) -> Self {
        let id = |kind: Option<&FurniType>| kind.map_or(0, |kind| kind.id);
        self.dialogs.kinds = Some(Kinds { dimmer: id(furnidata.find_wall(DIMMER)), toner: id(furnidata.find_floor(TONER)) });
        if mode.is_empty() {
            return self;
        }
        self.guest = if mode == VISITOR { Guest::Visitor } else { Guest::Owner };
        for furni in &mut self.furni {
            furni.x = AWAY;
            if let Stuff::Ints(_) = furni.stuff {
                furni.stuff = Stuff::Legacy;
            }
        }
        self.furni.extend(placements(furnidata, self.guest));
        self
    }
}

impl DemoFurniDialogs {
    fn send_dimmer(&self, out: &mut impl Sink, room: &DemoRoom) -> Result<(), String> {
        let Some(kinds) = self.kinds.as_ref() else { return Ok(()) };
        let Some(index) = room.wall.iter().position(|(kind, _, _)| *kind == kinds.dimmer) else { return Ok(()) };
        let Some(preset) = self.presets.iter().find(|preset| preset.id == self.selected) else { return Ok(()) };
        let state = if self.dimmer_on { 2 } else { 1 };
        let DimmerPreset { effect, color, brightness, keeps_furni_lights, .. } = *preset;
        let data = format!("{state},{},{effect},#{color:06X},{brightness},{keeps_furni_lights}", self.selected);
        let (kind, at, _) = &room.wall[index];
        out.send("ItemUpdate", |w| {
            w.str(&(FURTHER_WALL_ID + index as i32).to_string()).int(*kind).str(at).str(&data).int(-1).int(2).int(1);
        })
    }

    fn send_toner(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        out.send("ObjectDataUpdate", |w| {
            w.str(&id.to_string()).int(5).int(self.toner.len() as i32);
            for value in self.toner {
                w.int(value);
            }
        })
    }

    pub fn use_furni(&mut self, out: &mut impl Sink, room: &DemoRoom, id: i32) -> Result<bool, String> {
        let is_toner = self.kinds.as_ref().is_some_and(|kinds| room.is_kind(id, kinds.toner));
        if !is_toner {
            return Ok(false);
        }
        self.toner[0] = 1 - self.toner[0];
        self.send_toner(out, id)?;
        Ok(true)
    }

    pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let code = match text {
            ":costume" => 1,
            ":stage" => 4,
            ":audience" => 5,
            _ => return Ok(false),
        };
        out.send("CustomUserNotification", |w| {
            w.int(code);
        })?;
        Ok(true)
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "RoomDimmerGetPresets" => {
                let item_id = r.int().unwrap_or(0);
                let presets = RoomDimmerPresets { selected: self.selected, presets: self.presets.to_vec(), is_on: self.dimmer_on, item_id };
                out.send("RoomDimmerPresets", |w| presets.write(w))
            }
            "RoomDimmerSavePreset" => {
                let Ok(save) = RoomDimmerSavePreset::parse(r) else { return Ok(()) };
                if let Some(preset) = self.presets.iter_mut().find(|preset| preset.id == save.preset.id) {
                    *preset = save.preset;
                }
                if !save.apply {
                    return Ok(());
                }
                self.selected = save.preset.id;
                self.send_dimmer(out, room)
            }
            "RoomDimmerChangeState" => {
                self.dimmer_on = !self.dimmer_on;
                self.send_dimmer(out, room)
            }
            "SetRoomBackgroundColorData" => {
                let Ok(SetRoomBackgroundColorData { furni_id, hue, saturation, lightness }) = SetRoomBackgroundColorData::parse(r) else {
                    return Ok(());
                };
                self.toner = [self.toner[0], hue, saturation, lightness];
                self.send_toner(out, furni_id)
            }
            "SetObjectData" => {
                let Ok(data) = SetObjectData::parse(r) else { return Ok(()) };
                for (key, value) in &data.values {
                    room.dress(out, data.furni_id, key, value)?;
                }
                Ok(())
            }
            "SetCustomStackingHeight" => {
                let (id, centimeters) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                let height = if centimeters == ABOVE_STACK { 1.0 } else { f64::from(centimeters) / 100.0 };
                room.lift(out, id, |_| height, r.bool().ok())
            }
            "SetAdjacentCustomStackingHeight" => {
                let Ok(step) = SetAdjacentCustomStackingHeight::parse(r) else { return Ok(()) };
                let change = if step.adjacent == AdjacentHeight::Lower { -STEP } else { STEP };
                room.lift(out, step.furni_id, |height| (height + change).max(0.0), None)
            }
            "SetMannequinFigure" => {
                let id = r.int().unwrap_or(0);
                room.dress(out, id, "FIGURE", OWN_FIGURE)
            }
            "SetMannequinName" => {
                let Ok(SetMannequinName { furni_id, name }) = SetMannequinName::parse(r) else { return Ok(()) };
                room.dress(out, furni_id, "OUTFIT_NAME", &name)
            }
            "OpenMysteryTrophy" => OpenMysteryTrophy::parse(r).map_or(Ok(()), |open| room.pickup(out, open.furni_id)),
            "RecolorFurniture" => {
                let Ok(RecolorFurniture { furni_id, scope, color }) = RecolorFurniture::parse(r) else { return Ok(()) };
                let [_, red, green, blue] = color.to_be_bytes().map(i16::from);
                let painted = room.recolor(furni_id, scope, [red, green, blue]);
                out.send("FurniRecolorUpdate", |w| {
                    w.int(1).int(painted.len() as i32);
                    painted.iter().for_each(|id| {
                        w.int(*id);
                    });
                    w.short(red).short(green).short(blue);
                })
            }
            "GetBadgeInfo" => {
                let info = BadgeInfo { id: 1, code: r.string().unwrap_or_default(), owner_count: 42, rarity: 3 };
                out.send("BadgeInfo", |w| info.write(w))
            }
            _ => Ok(()),
        }
    }
}

impl DemoRoom {
    fn lift(&mut self, out: &mut impl Sink, id: i32, height: impl FnOnce(f64) -> f64, several: Option<bool>) -> Result<(), String> {
        let index = Self::index(id);
        let Some(furni) = self.furni.get_mut(index) else { return Ok(()) };
        furni.z = height(furni.z);
        furni.extra = several.map_or(furni.extra, i32::from);
        let furni = &self.furni[index];
        out.send("ObjectUpdate", |w| Self::object(w, index, furni))?;
        self.send_heights(out, furni)
    }

    fn dress(&mut self, out: &mut impl Sink, id: i32, key: &str, value: &str) -> Result<(), String> {
        let Some(Stuff::Map(values)) = self.stuff_mut(id) else { return Ok(()) };
        if let Some((_, old)) = values.iter_mut().find(|(known, _)| known == key) {
            value.clone_into(old);
        }
        self.send_data(out, id)
    }
}
