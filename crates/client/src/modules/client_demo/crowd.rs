use assets::gamedata::Furnidata;
use proto::wire::Writer;
use room::heightmap::FloorMap;

use super::room::{DemoRoom, Furni, Sink, UnitSpec, direction, unit};
use super::special::Stuff;

pub const CROWD: &str = "demo.crowd";
pub const PILE: &str = "demo.pile";
pub const QUIET: &str = "demo.quiet";
pub const EMPTY: &str = "demo.empty";

const FIRST_UNIT: i32 = 100;
const FIRST_ACCOUNT: i32 = 10_000;
const TILES_PER_FURNI: usize = 4;
const TILES_PER_AVATAR: usize = 3;
const LARGEST_SIDE: usize = 60;
const FURNI_PER_WALL_ITEM: usize = 10;
const WALL_STEP: usize = 2;
const RESTING: u32 = 4;
const TALKERS_PER_TICK: usize = 2;
const DANCES: i32 = 5;

const FIGURES: [(&str, &str); 6] = [
    ("M", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62"),
    ("F", "hr-890-42.hd-600-1.ch-635-73.lg-716-66.sh-735-68"),
    ("F", "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62"),
    ("M", "hr-100-61.hd-190-1.ch-215-66.lg-275-82.sh-290-80"),
    ("M", "hr-831-45.hd-180-1.ch-210-66.lg-270-82.sh-290-80"),
    ("F", "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68.ha-1003-88"),
];
const COLORS: [&str; 5] = ["62", "66", "73", "82", "92"];
const HEART: i32 = 11;
const LINES: [&str; 5] = [
    "Hello everyone",
    "Has anybody seen my dragon lamp?",
    "I am looking for a table and two chairs to finish the dining room",
    "Follow me!",
    "This room is getting crowded",
];
const FLOOR: [(&str, i32, &str); 12] = [
    ("chair_norja", 2, "0"),
    ("rare_dragonlamp*1", 2, "1"),
    ("table_norja_med", 0, "0"),
    ("rare_fountain*1", 0, "1"),
    ("plant_big_cactus", 0, "0"),
    ("chair_norja*2", 4, "0"),
    ("party_beamer", 2, "1"),
    ("bed_polyfon", 0, "0"),
    ("rare_dragonlamp*8", 4, "1"),
    ("classic1_pillar", 0, "0"),
    ("fireworks_10", 0, "1"),
    ("bottle", 0, "3"),
];
const GUILD: [&str; 2] = ["gld_pennant", "gld_gate"];
const MANNEQUIN: &str = "boutique_mannequin1";
const OUTFITS: [(&str, &str); 3] =
    [("M", "ch-255-82.lg-3216-110.sh-3115-92"), ("M", "ch-215-66.lg-270-79"), ("F", "ch-635-73.lg-716-66.sh-735-68")];
const GUILD_EVERY: usize = 8;
const MANNEQUIN_EVERY: usize = 15;
const STILL: [(&str, (i32, i32)); 4] =
    [("chair_norja", (6, 3)), ("table_norja_med", (7, 3)), ("plant_big_cactus", (12, 1)), ("bed_polyfon", (5, 1))];
const HUNG: [(&str, &str); 4] = [("window_skyscraper", "0"), ("hc_wall_lamp", "1"), ("wallmirror", "0"), ("industrialfan", "1")];

#[derive(Debug, Clone)]
struct Walker {
    at: (i32, i32),
    facing: i32,
}

#[derive(Debug, Clone, Default)]
pub struct DemoCrowd {
    walkers: Vec<Walker>,
    free: Vec<bool>,
    side: usize,
    seed: u32,
    spoken: usize,
    hearts: usize,
    talkers: usize,
}

fn enlarged(model: &str, side: usize) -> String {
    let base: Vec<&[u8]> = model.split('\r').filter(|row| !row.is_empty()).map(str::as_bytes).collect();
    let mut out = String::with_capacity((side + 1) * side);
    for y in 0..side {
        for x in 0..side {
            let kept = base.get(y).filter(|_| y + 1 < base.len()).and_then(|row| row.get(x)).copied();
            out.push(if y == 0 || x == 0 { 'x' } else { kept.map_or('0', char::from) });
        }
        out.push('\r');
    }
    out
}

fn beyond(base: (usize, usize), side: usize) -> impl Iterator<Item = (i32, i32)> {
    (0..side)
        .flat_map(move |y| (0..side).map(move |x| (x, y)))
        .filter(move |&(x, y)| x > 0 && y > 0 && (x > base.0 || y > base.1) && x % 2 == 0 && y % 2 == 0)
        .map(|(x, y)| (x as i32, y as i32))
}

fn stuff(index: usize) -> Option<(&'static str, Stuff)> {
    if index.is_multiple_of(MANNEQUIN_EVERY) {
        let (gender, figure) = OUTFITS[index / MANNEQUIN_EVERY % OUTFITS.len()];
        let values = [("GENDER", gender), ("FIGURE", figure), ("OUTFIT_NAME", "Demo")];
        return Some((MANNEQUIN, Stuff::Map(values.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect())));
    }
    index.is_multiple_of(GUILD_EVERY).then(|| (GUILD[index / GUILD_EVERY % GUILD.len()], Stuff::Strings(&super::stock::GUILD_VALUES)))
}

fn piled(furnidata: &Furnidata, index: usize, (x, y): (i32, i32)) -> Option<Furni> {
    if let Some((class, stuff)) = stuff(index) {
        return furnidata.find_floor(class).map(|kind| Furni { stuff, ..Furni::of(kind, x, y, 0.0, 2, "0") });
    }
    let (class, dir, state) = FLOOR[index % FLOOR.len()];
    furnidata.find_floor(class).map(|kind| Furni::of(kind, x, y, 0.0, dir, state))
}

impl DemoCrowd {
    fn is_free(&self, x: i32, y: i32) -> bool {
        let side = self.side as i32;
        (0..side).contains(&x) && (0..side).contains(&y) && self.free[(y * side + x) as usize]
    }

    fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    fn step(&mut self, index: usize) -> Option<(i32, i32)> {
        if self.random().is_multiple_of(RESTING) || index < self.hearts {
            return None;
        }
        let (x, y) = self.walkers[index].at;
        let turn = self.random() as i32;
        let heading = self.walkers[index].facing;
        (0..8).map(|i| if i == 0 { heading } else { (turn + i) % 8 }).find_map(|dir| {
            let (dx, dy) = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)][dir as usize];
            self.is_free(x + dx, y + dy).then_some((x + dx, y + dy))
        })
    }

    pub fn enter(&self, out: &mut impl Sink) -> Result<(), String> {
        if self.walkers.is_empty() {
            return Ok(());
        }
        out.send("Users", |w| {
            w.int(self.walkers.len() as i32);
            for (i, walker) in self.walkers.iter().enumerate() {
                write_walker(w, i, walker);
            }
        })?;
        for i in (0..self.walkers.len()).step_by(RESTING as usize) {
            out.send("Dance", |w| {
                w.int(FIRST_UNIT + i as i32).int(i as i32 % DANCES);
            })?;
        }
        Ok(())
    }

    pub fn enter_alone(&self, out: &mut impl Sink, at: (i32, i32)) -> Result<(), String> {
        out.send("Items", |w| {
            w.int(1).int(1).str("Demo").int(0);
        })?;
        out.send("Users", |w| {
            w.int(1);
            let (gender, figure) = FIGURES[0];
            unit(w, UnitSpec { id: 1, name: "Demo", motto: "Rust", figure, index: 0, at, dir: 2, kind: 1 });
            write_membership(w, gender);
        })
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        if self.walkers.is_empty() {
            return Ok(());
        }
        let steps: Vec<Option<(i32, i32)>> = (0..self.walkers.len()).map(|i| self.step(i)).collect();
        out.send("UserUpdate", |w| {
            w.int(steps.len() as i32);
            for (i, (walker, step)) in self.walkers.iter_mut().zip(&steps).enumerate() {
                let (x, y) = walker.at;
                let mut status = if i < self.hearts { format!("/sign {HEART}/") } else { String::from("/") };
                if let Some((nx, ny)) = *step {
                    walker.facing = direction(nx - x, ny - y);
                    status = format!("/mv {nx},{ny},0/");
                    walker.at = (nx, ny);
                }
                w.int(FIRST_UNIT + i as i32).int(x).int(y).str("0").int(walker.facing).int(walker.facing).int(0).str(&status).int(0);
            }
        })?;
        for _ in 0..self.talkers {
            let speaker = self.random() as usize % self.walkers.len();
            let line = LINES[self.spoken % LINES.len()];
            self.spoken += 1;
            out.send("Chat", |w| {
                w.int(FIRST_UNIT + speaker as i32).str(line).int(0).int(0).int(0).int(0);
            })?;
        }
        Ok(())
    }
}

fn write_walker(w: &mut Writer, i: usize, walker: &Walker) {
    let (gender, figure) = FIGURES[i % FIGURES.len()];
    let figure = format!("{figure}.cc-3075-{}", COLORS[i / FIGURES.len() % COLORS.len()]);
    let name = format!("Walker{i}");
    let id = FIRST_ACCOUNT + i as i32;
    unit(
        w,
        UnitSpec {
            id,
            name: &name,
            motto: "walking",
            figure: &figure,
            index: FIRST_UNIT + i as i32,
            at: walker.at,
            dir: walker.facing,
            kind: 1,
        },
    );
    write_membership(w, gender);
}

fn write_membership(w: &mut Writer, gender: &str) {
    w.str(gender).int(0).int(0).str("").str("").int(0).bool(false).str("").str("").int(0).int(-1).int(0);
}

impl DemoRoom {
    pub fn quieted(mut self, furnidata: &Furnidata) -> Self {
        self.quiet = true;
        self.furni = STILL.iter().filter_map(|&(class, (x, y))| Some(Furni::of(furnidata.find_floor(class)?, x, y, 0.0, 2, "0"))).collect();
        self
    }

    pub fn emptied(mut self) -> Self {
        self.quiet = true;
        self.furni.clear();
        self.wall.clear();
        self.wired = Default::default();
        self
    }

    pub fn with_crowd(self, furnidata: &Furnidata, avatars: usize, pile: usize) -> Self {
        if avatars + pile == 0 {
            return self;
        }
        let base = (self.map.width, self.map.height);
        let tiles = base.0 * base.1 + pile * TILES_PER_FURNI + avatars * TILES_PER_AVATAR;
        let side = ((tiles as f64).sqrt().ceil() as usize + 1).min(LARGEST_SIDE);
        self.enlarged_to(furnidata, side, avatars, pile)
    }

    pub(super) fn enlarged_to(mut self, furnidata: &Furnidata, side: usize, avatars: usize, pile: usize) -> Self {
        let base = (self.map.width, self.map.height);
        self.model = enlarged(&self.model, side);
        self.map = FloorMap::parse(&self.model, false, -1);
        let hung = pile / FURNI_PER_WALL_ITEM;
        let spots = beyond(base, side);
        self.furni.extend(spots.take(pile - hung).enumerate().filter_map(|(i, at)| piled(furnidata, i, at)));
        self.wall.extend((0..hung).filter_map(|i| {
            let (class, state) = HUNG[i % HUNG.len()];
            let along = base.0 + 1 + (i / 2) * WALL_STEP;
            let at = if i.is_multiple_of(2) { format!(":w=0,{along} l=6,58 l") } else { format!(":w={along},0 l=8,52 r") };
            let kind = furnidata.find_wall(class).filter(|_| along + 1 < side)?;
            Some((kind.id, at, state.to_string()))
        }));
        let mut free = vec![false; side * side];
        for (at, free) in free.iter_mut().enumerate() {
            let (x, y) = (at % side, at / side);
            *free = x > 0 && y > 0 && (x > base.0 || y > base.1);
        }
        for furni in &self.furni {
            let span = furni.width.max(furni.length);
            for (x, y) in (0..span).flat_map(|dy| (0..span).map(move |dx| (furni.x + dx, furni.y + dy))) {
                if furni.covers(x, y) && (0..side as i32).contains(&x) && (0..side as i32).contains(&y) {
                    free[y as usize * side + x as usize] = false;
                }
            }
        }
        let open: Vec<(i32, i32)> =
            free.iter().enumerate().filter(|(_, free)| **free).map(|(at, _)| ((at % side) as i32, (at / side) as i32)).collect();
        let spread = (open.len() / avatars.max(1)).max(1);
        let walkers = open.iter().step_by(spread).take(avatars).enumerate().map(|(i, &at)| Walker { at, facing: i as i32 % 8 }).collect();
        self.crowd = DemoCrowd { walkers, free, side, seed: 1, spoken: 0, hearts: 0, talkers: TALKERS_PER_TICK };
        self
    }

    pub(super) fn watching(mut self, hearts: usize) -> Self {
        (self.crowd.hearts, self.crowd.talkers) = (hearts, 0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_enlarged_model_keeps_the_original_floor() {
        let model = enlarged("xxx\rx01\rx00\rxxx\r", 6);
        let map = FloorMap::parse(&model, false, -1);
        assert_eq!((map.width, map.height), (6, 6));
        assert_eq!((map.get(1, 1), map.get(2, 1), map.get(5, 5)), (0, 1, 0));
        assert!(map.get(0, 3) < 0 && map.get(3, 0) < 0);
    }

    struct Statuses(Vec<i32>);

    impl Sink for Statuses {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut proto::wire::Writer)) -> Result<(), String> {
            let mut bytes = Vec::new();
            let mut writer = proto::wire::Writer::begin(&mut bytes, 0);
            body(&mut writer);
            let range = writer.finish();
            if name == "UserUpdate" {
                let read = proto::messages::parse_statuses(&mut proto::wire::Reader::new(&bytes[range][6..])).map_err(|e| e.to_string())?;
                self.0.extend(read.iter().map(|status| status.index));
            }
            Ok(())
        }
    }

    #[test]
    fn every_walker_is_read_from_the_movement_message() {
        let walkers = [(1, 1), (3, 3)].map(|at| Walker { at, facing: 3 }).to_vec();
        let mut crowd = DemoCrowd { walkers, free: vec![true; 25], side: 5, seed: 1, spoken: 0, hearts: 0, talkers: 0 };
        let mut read = Statuses(Vec::new());
        crowd.tick(&mut read).expect("the client reads what the demo writes");
        assert_eq!(read.0, [FIRST_UNIT, FIRST_UNIT + 1]);
    }

    #[test]
    fn walkers_only_step_on_free_tiles() {
        let side = 5;
        let free: Vec<bool> = (0..side * side).map(|at| at % side > 0 && at / side > 0 && at != 12).collect();
        let mut crowd = DemoCrowd { walkers: vec![Walker { at: (1, 1), facing: 3 }], free, side, seed: 1, spoken: 0, hearts: 0, talkers: 0 };
        for _ in 0..200 {
            if let Some(at) = crowd.step(0) {
                assert!(crowd.is_free(at.0, at.1), "{at:?}");
                crowd.walkers[0].at = at;
            }
        }
    }
}
