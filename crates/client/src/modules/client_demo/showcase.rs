use assets::gamedata::Furnidata;

use super::room::{DemoRoom, Furni, Sink};
use super::special::Stuff;

pub const SHOWCASE: &str = "demo.showcase";
const LANDSCAPE: &str = "1.1";
const BURST_TICKS: u32 = 12;
const READY: &str = "1";
const FIRED: &str = "2";
const ROCKETS: &str = "fireworks_";

const BADGE: Stuff = Stuff::Strings(&["0", "ACH_RoomEntry1", "Demo", "01-01-2026"]);
const ACHIEVED: Stuff = Stuff::Strings(&["2", "ACH_RoomEntry1", "Demo", "01-01-2026"]);

const FURNI: &[(&str, i32, i32, i32, &str, Stuff)] = &[
    ("badge_display", 5, 2, 2, "0", BADGE),
    ("badge_display4", 7, 2, 4, "0", BADGE),
    ("ach_resolution_test", 9, 2, 0, "2", ACHIEVED),
    ("guild_forum", 11, 1, 0, "0", Stuff::Strings(&super::stock::GUILD_VALUES)),
    ("planet_of_love", 5, 5, 0, "0", Stuff::Legacy),
    ("party_beamer", 5, 7, 2, "1", Stuff::Legacy),
    ("fireworks_10", 8, 5, 0, READY, Stuff::Legacy),
    ("fireworks_06", 11, 5, 0, READY, Stuff::Legacy),
    ("val13_water", 7, 7, 0, "54", Stuff::Legacy),
    ("val13_water", 9, 7, 0, "390", Stuff::Legacy),
    ("bw_water_1", 11, 9, 0, "0", Stuff::Legacy),
    ("test_builder_placeholder", 5, 9, 0, "0", Stuff::Legacy),
    ("tent_orange", 8, 10, 0, "0", Stuff::Legacy),
];

const WALL: &[(&str, &str)] = &[
    ("window_skyscraper", ":w=3,2 l=6,58 l"),
    ("window_diner", ":w=3,8 l=2,50 l"),
    ("window_romantic_wide", ":w=6,0 l=10,60 r"),
    ("window_70s_wide", ":w=9,0 l=0,52 r"),
];

#[derive(Debug, Clone)]
pub struct Showcase {
    pub landscape: String,
    ticks: u32,
}

impl Default for Showcase {
    fn default() -> Self {
        Self { landscape: LANDSCAPE.into(), ticks: 0 }
    }
}

impl DemoRoom {
    pub fn with_showcase(mut self, furnidata: &Furnidata, landscape: &str) -> Self {
        if landscape.is_empty() {
            return self;
        }
        self.showcase = Showcase { landscape: landscape.into(), ticks: 1 };
        self.furni = FURNI
            .iter()
            .filter_map(|(class, x, y, dir, state, stuff)| {
                let mut furni = Furni::of(furnidata.find_floor(class)?, *x, *y, 0.0, *dir, state);
                furni.stuff = stuff.clone();
                Some(furni)
            })
            .collect();
        self.wall =
            WALL.iter().filter_map(|&(class, at)| Some((furnidata.find_wall(class)?.id, at.to_string(), "0".to_string()))).collect();
        self.rockets = FURNI
            .iter()
            .filter(|(class, ..)| class.starts_with(ROCKETS))
            .filter_map(|(class, ..)| self.find(furnidata.find_floor(class)?.id))
            .collect();
        self
    }

    pub(super) fn tick_showcase(&mut self, out: &mut impl Sink) -> Result<(), String> {
        if self.rockets.is_empty() {
            return Ok(());
        }
        self.showcase.ticks += 1;
        let state = match self.showcase.ticks % BURST_TICKS {
            0 => READY,
            4 => FIRED,
            _ => return Ok(()),
        };
        for id in &self.rockets {
            out.send("ObjectDataUpdate", |w| {
                w.str(&id.to_string()).int(0).str(state);
            })?;
        }
        Ok(())
    }
}
