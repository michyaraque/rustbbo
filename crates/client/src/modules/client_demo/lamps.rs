use assets::gamedata::{Furnidata, Variables};

use super::room::{DemoRoom, Furni, Sink, UnitSpec, unit};
use crate::engine::options::{Display, RoomLighting};

pub const LIGHTING: &str = "demo.lighting";
pub const LAMPS: &str = "demo.lamps";
pub const DIMMED: &str = "demo.dimmed";
const DIMMER: &str = "roomdimmer";
const FIRST_GUEST: i32 = 40;

const FLOOR: &[(&str, i32, i32, f64, i32, &str)] = &[
    ("easter_c22_rockfloor", 6, 7, 0.0, 0, "0"),
    ("easter_c22_rockfloor", 8, 7, 0.0, 0, "0"),
    ("lc_tile2", 6, 9, 0.0, 0, "0"),
    ("lc_tile2", 8, 9, 0.0, 0, "0"),
    ("bed_polyfon", 11, 2, 0.0, 4, "0"),
    ("table_norja_med", 8, 6, 0.0, 0, "0"),
    ("chair_norja*2", 10, 6, 0.0, 6, "0"),
    ("plant_big_cactus", 5, 3, 0.0, 0, "0"),
    ("lamp2_armas", 4, 1, 0.0, 0, "1"),
    ("rare_dragonlamp*5", 11, 3, 0.0, 2, "1"),
    ("pixel_light_pink", 12, 1, 0.0, 0, "1"),
    ("disco_c26_ledtube", 12, 5, 0.0, 0, "2"),
    ("suncity_c19_streetlight", 5, 7, 0.0, 0, "0"),
    ("rela_candles3", 9, 8, 0.0, 0, "1"),
    ("xmas_c22_hangingwalllights", 12, 7, 0.0, 180, "1"),
    ("rela_candle1", 7, 8, 0.0, 0, "1"),
    ("eco_lamp3", 9, 10, 0.0, 0, "1"),
    ("fall_c23_campfire", 7, 9, 0.0, 0, "0"),
    ("xmas_c15_decotree", 5, 10, 2.0, 0, "6"),
];
const WALL: &[(&str, &str, &str)] = &[
    ("hc_wall_lamp", ":w=11,0 l=6,50 r", "1"),
    ("uni_fairylights", ":w=10,0 l=6,40 r", "1"),
    ("poster", ":w=3,3 l=6,40 l", "16"),
    ("window_single_default", ":w=6,0 l=6,46 r", "0"),
    ("window_skyscraper", ":w=8,0 l=6,60 r", "0"),
    ("torch", ":w=3,7 l=8,50 l", "1"),
];

impl DemoRoom {
    pub fn with_lamps(mut self, furnidata: &Furnidata, dimmed: Option<&str>) -> Self {
        let floor = FLOOR
            .iter()
            .filter_map(|&(class, x, y, z, direction, state)| Some(Furni::of(furnidata.find_floor(class)?, x, y, z, direction, state)));
        (self.quiet, self.is_lit) = (true, true);
        self.furni = floor.collect();
        let wall = WALL
            .iter()
            .filter_map(|&(class, at, state)| furnidata.find_wall(class).map(|kind| (kind.id, at.to_string(), state.to_string())));
        self.wall = wall.collect();
        if let Some(color) = dimmed {
            self.wall.extend(furnidata.find_wall(DIMMER).map(|kind| (kind.id, ":w=8,0 l=2,40 r".into(), format!("2,1,1,{color},110"))));
        }
        self
    }
}

pub fn visit(out: &mut impl Sink) -> Result<(), String> {
    let guests = [
        ("Alma", "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62", (7, 3), 2),
        ("Ruth", "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68", (9, 7), 4),
        ("Rolly", "hr-100-61.hd-190-1.ch-215-66.lg-275-82.sh-290-80", (11, 6), 6),
    ];
    out.send("Users", |w| {
        w.int(guests.len() as i32);
        for (index, (name, figure, at, dir)) in (FIRST_GUEST..).zip(guests) {
            unit(w, UnitSpec { id: -index, name, motto: "", figure, index, at, dir, kind: 3 });
        }
    })
}

pub fn choose(variables: &Variables, display: &mut Display) {
    if let Some(lighting) = variables.get(LIGHTING).as_deref().and_then(RoomLighting::named) {
        display.lighting = Some(lighting);
    }
}
