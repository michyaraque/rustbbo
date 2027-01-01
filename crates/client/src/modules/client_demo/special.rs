use assets::gamedata::Furnidata;
use proto::wire::Writer;

use super::room::Furni;

const LIMITED: i32 = 256;

#[derive(Clone)]
pub enum Stuff {
    Legacy,
    Strings(&'static [&'static str]),
    Ints(&'static [i32]),
    Map(Vec<(String, String)>),
    Crackable { hits: i32, target: i32 },
    Limited { serial: i32, series: i32 },
    HighScore { score_type: i32, clear_type: i32, entries: &'static [(i32, &'static [&'static str])] },
}

const CHANNELS: [&str; 3] = ["r", "g", "b"];

impl Stuff {
    pub fn channels(&self) -> Option<[&str; 3]> {
        let Self::Map(values) = self else { return None };
        let value = |name: &str| values.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
        Some([value(CHANNELS[0])?, value(CHANNELS[1])?, value(CHANNELS[2])?])
    }

    pub fn paint(&mut self, channels: [i16; 3]) {
        let Self::Map(values) = self else { return };
        for (name, channel) in CHANNELS.into_iter().zip(channels) {
            values.iter_mut().filter(|(key, _)| key == name).for_each(|(_, value)| *value = channel.to_string());
        }
    }
}

pub const TONER: &str = "roombg_color";
pub const BLUE: [i32; 4] = [1, 140, 200, 90];

impl Stuff {
    pub fn write(&self, w: &mut Writer, state: &str) {
        match self {
            Self::Legacy => {
                w.int(0).str(state);
            }
            Self::Limited { serial, series } => {
                w.int(LIMITED).str(state).int(*serial).int(*series);
            }
            Self::Strings(values) => {
                w.int(2).int(values.len() as i32);
                for value in values.iter() {
                    w.str(value);
                }
            }
            Self::Ints(values) => {
                w.int(5).int(values.len() as i32);
                for &v in values.iter() {
                    w.int(v);
                }
            }
            Self::Map(values) => {
                w.int(1).int(values.len() as i32);
                for (key, value) in values {
                    w.str(key).str(value);
                }
            }
            Self::Crackable { hits, target } => {
                w.int(7).str(state).int(*hits).int(*target);
            }
            Self::HighScore { score_type, clear_type, entries } => {
                w.int(6).str(state).int(*score_type).int(*clear_type).int(entries.len() as i32);
                for (score, users) in entries.iter() {
                    w.int(*score).int(users.len() as i32);
                    for user in users.iter() {
                        w.str(user);
                    }
                }
            }
        }
    }

    pub fn keeps_its_data_on_use(&self) -> bool {
        matches!(self, Self::HighScore { .. } | Self::Crackable { .. })
    }
}

const FLOOR: &[(&str, i32, i32, i32, &str, Stuff)] = &[
    ("fball_counter", 9, 1, 0, "125", Stuff::Legacy),
    ("bb_score_b", 11, 1, 2, "37", Stuff::Legacy),
    (TONER, 12, 3, 2, "1", Stuff::Ints(&BLUE)),
    ("bottle", 11, 2, 2, "3", Stuff::Legacy),
    ("conf_area_hide", 10, 8, 0, "0", Stuff::Ints(&[0, 9, 7, 2, 2, 0, 0, 0])),
    ("highscore_classic*3", 10, 4, 2, "0", Stuff::HighScore { score_type: 2, clear_type: 2, entries: HIGH_SCORES }),
    ("gld_pennant", 12, 6, 2, "0", Stuff::Strings(&super::stock::GUILD_VALUES)),
];

const HIGH_SCORES: &[(i32, &[&str])] = &[(1250, &["Alma"]), (980, &["Nico", "Vera"]), (640, &["Demo"])];

const WALL: &[(&str, &str, &str)] = &[("roomdimmer", ":w=12,0 l=6,40 r", "1,1,1,#000000,255")];

pub fn floor(furnidata: &Furnidata) -> impl Iterator<Item = Furni> + '_ {
    FLOOR.iter().filter_map(|(class, x, y, dir, state, stuff)| {
        let mut furni = Furni::of(furnidata.find_floor(class)?, *x, *y, 0.0, *dir, state);
        furni.stuff = stuff.clone();
        Some(furni)
    })
}

pub fn wall(furnidata: &Furnidata) -> impl Iterator<Item = (i32, String, String)> + '_ {
    WALL.iter().filter_map(|&(class, at, state)| furnidata.find_wall(class).map(|f| (f.id, at.to_string(), state.to_string())))
}
