use assets::gamedata::Furnidata;
use proto::wire::Writer;

use super::room::Furni;

#[derive(Clone)]
pub enum Stuff {
    Legacy,
    Ints(&'static [i32]),
    Map(&'static [(&'static str, &'static str)]),
}

impl Stuff {
    pub fn write(&self, w: &mut Writer, state: &str) {
        match self {
            Self::Legacy => {
                w.int(0).str(state);
            }
            Self::Ints(values) => {
                w.int(5).int(values.len() as i32);
                for &v in values.iter() {
                    w.int(v);
                }
            }
            Self::Map(pairs) => {
                w.int(1).int(pairs.len() as i32);
                for &(k, v) in pairs.iter() {
                    w.str(k).str(v);
                }
            }
        }
    }
}

const FLOOR: &[(&str, i32, i32, i32, &str, Stuff)] = &[
    ("fball_counter", 9, 1, 0, "125", Stuff::Legacy),
    ("bb_score_b", 11, 1, 2, "37", Stuff::Legacy),
    ("roombg_color", 12, 3, 2, "1", Stuff::Ints(&[1, 140, 200, 90])),
    ("bottle", 11, 2, 2, "3", Stuff::Legacy),
    ("ads_background", 4, 1, 1, "0", Stuff::Map(BACKGROUND)),
    ("conf_area_hide", 10, 8, 0, "0", Stuff::Ints(&[0, 9, 7, 2, 2, 0, 0, 0])),
];

const BACKGROUND: &[(&str, &str)] = &[
    ("imageUrl", "https://images.habbo.com/c_images/web_promo_small/spromo_Chess_Bundle.png"),
    ("offsetX", "0"),
    ("offsetY", "-130"),
    ("offsetZ", "0"),
];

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
