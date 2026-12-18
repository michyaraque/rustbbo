use assets::gamedata::Furnidata;

use super::room::{Furni, Sink};

const ROLLER: &str = "queue_tile1*0";
const EAST: i32 = 2;
const WEST: i32 = 6;
const SLIDE_EVERY: u32 = 4;
const AVATAR_LANE: [(i32, i32); 2] = [(11, 10), (12, 10)];
const FURNI_LANE: [(i32, i32); 2] = [(11, 11), (12, 11)];
const RIDER: &str = "chair_norja*3";
pub const RIDER_INDEX: i32 = 20;
pub const RIDER_START: (i32, i32) = AVATAR_LANE[0];
const SLIDE: i32 = 2;

pub fn furni(furnidata: &Furnidata) -> Vec<Furni> {
    let Some(roller) = furnidata.find_floor(ROLLER) else { return Vec::new() };
    let mut out: Vec<Furni> = [AVATAR_LANE, FURNI_LANE]
        .into_iter()
        .flat_map(|lane| [(lane[0], EAST), (lane[1], WEST)])
        .map(|((x, y), dir)| Furni::of(roller, x, y, 0.0, dir, "0"))
        .collect();
    if let Some(rider) = furnidata.find_floor(RIDER) {
        out.push(Furni::of(rider, FURNI_LANE[0].0, FURNI_LANE[0].1, roller.height, EAST, "0"));
    }
    out
}

#[derive(Default, Clone)]
pub struct DemoRollers {
    ticks: u32,
    back: bool,
}

fn id_at(furni: &[Furni], (x, y): (i32, i32), roller: bool) -> Option<i32> {
    furni.iter().position(|f| f.x == x && f.y == y && (f.z == 0.0) == roller).map(|i| 1000 + i as i32)
}

impl DemoRollers {
    pub fn tick(&mut self, out: &mut impl Sink, furni: &mut [Furni]) -> Result<(), String> {
        self.ticks += 1;
        if !self.ticks.is_multiple_of(SLIDE_EVERY) {
            return Ok(());
        }
        let (from, to) = if self.back { (1, 0) } else { (0, 1) };
        self.back = !self.back;
        for (lane, rider) in [(AVATAR_LANE, None), (FURNI_LANE, id_at(furni, FURNI_LANE[from], false))] {
            let Some(roller) = id_at(furni, lane[from], true) else { continue };
            let height = furni.iter().find(|f| f.x == lane[from].0 && f.y == lane[from].1 && f.z == 0.0).map_or(0.0, |f| f.height);
            let (a, b) = (lane[from], lane[to]);
            let z = height.to_string();
            out.send("SlideObjectBundle", |w| {
                w.int(a.0).int(a.1).int(b.0).int(b.1);
                match rider {
                    Some(id) => {
                        w.int(1).int(id).str(&z).str(&z);
                    }
                    None => {
                        w.int(0);
                    }
                }
                w.int(roller);
                if rider.is_none() {
                    w.int(SLIDE).int(RIDER_INDEX).str(&z).str(&z);
                }
            })?;
            if let Some(f) = rider.and_then(|id| furni.get_mut((id - 1000) as usize)) {
                (f.x, f.y) = b;
            }
        }
        Ok(())
    }
}
