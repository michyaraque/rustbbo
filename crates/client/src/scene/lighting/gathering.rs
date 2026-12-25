use std::sync::Arc;

use glam::DVec3;
use render::{Caster, Grade, Lamp, Lighting, MOST_LAMPS, Opening, Projection, Relief, Surface};
use room::heightmap::FloorMap;

use super::casting::Casters;
use super::glowing::{Lamps, Wanted};
use super::relief::{Obstacle, Obstacles};
use super::{Mood, Wishes, single};
use crate::engine::pick::Target;

const SHORTEST_REACH: f32 = 3.0;
const REACH_OF_STRENGTH: f32 = 3.4;
const SMALLEST_CELL: f32 = 0.5;
const LARGEST_CELL: f32 = 8.0;
const MOST_WINDOWS: usize = 24;
const BEAM_REACH: f32 = 8.0;
const MOST_SHADED: usize = 28;
const OWN_STRENGTH: f32 = 1.3;
const PILE: f32 = 0.35;
const MOST_PILED: f32 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Object(Target),
    Plugin(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    pub owner: Owner,
    pub at: DVec3,
    pub color: [f32; 3],
    pub strength: f32,
}

#[derive(Debug, Clone, Copy)]
struct Gathered {
    source: Source,
    cell: (i32, i32, i32),
}

pub struct Lights {
    mood: Option<Mood>,
    shown: Option<Mood>,
    room: Option<i32>,
    keeps_ambient: bool,
    dt: f32,
    cell: f32,
    projection: Projection,
    sources: Vec<Gathered>,
    own: Vec<Wanted>,
    windows: Vec<(DVec3, Opening, u16)>,
    wanted: Vec<Wanted>,
    glowing: Lamps,
    lamps: Vec<Lamp>,
    blocking: Vec<Obstacle>,
    casters: Casters,
    obstacles: Obstacles,
    relief: Option<Arc<Relief>>,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            mood: None,
            shown: None,
            room: None,
            keeps_ambient: false,
            dt: 0.0,
            cell: SMALLEST_CELL,
            projection: Projection::default(),
            sources: Vec::new(),
            own: Vec::new(),
            windows: Vec::new(),
            wanted: Vec::new(),
            glowing: Lamps::default(),
            lamps: Vec::new(),
            blocking: Vec::new(),
            casters: Casters::default(),
            obstacles: Obstacles::default(),
            relief: None,
        }
    }
}

fn cell_of(at: DVec3, size: f32) -> (i32, i32, i32) {
    let [x, y, z] = single(at).map(|value| (value / size).round() as i32);
    (x, y, z)
}

fn joined(sources: &mut Vec<Gathered>, size: f32) {
    for gathered in sources.iter_mut() {
        gathered.cell = cell_of(gathered.source.at, size);
    }
    sources.sort_by(|a, b| a.cell.cmp(&b.cell).then(b.source.strength.total_cmp(&a.source.strength)));
    sources.dedup_by(|next, kept| {
        if next.cell != kept.cell {
            return false;
        }
        let (own, other) = (kept.source.strength, next.source.strength);
        let whole = (own + other).max(f32::MIN_POSITIVE);
        for (color, added) in kept.source.color.iter_mut().zip(next.source.color) {
            *color = (*color * own + added * other) / whole;
        }
        kept.source.at = kept.source.at.lerp(next.source.at, f64::from(other / whole));
        kept.source.strength = (own + other * PILE).min(own.max(MOST_PILED));
        true
    });
}

impl Lights {
    pub fn clear(&mut self) {
        self.mood = None;
        self.sources.clear();
        self.own.clear();
        self.windows.clear();
        self.wanted.clear();
        self.lamps.clear();
        self.blocking.clear();
        self.casters.clear();
        self.relief = None;
    }

    pub fn start(&mut self, wishes: &Wishes, room: Option<i32>, dt: f32) {
        if self.room != room {
            self.room = room;
            self.shown = None;
            self.glowing.forget();
        } else if self.shown.is_none() && wishes.mood().is_some() {
            self.shown = Some(Mood::PLAIN);
        }
        self.dt = dt;
        self.mood = wishes.mood().or_else(|| self.shown.map(|_| Mood::PLAIN)).filter(|_| room.is_some());
        self.keeps_ambient = wishes.air.ambient.is_some();
    }

    pub fn place(&mut self, id: u32, at: DVec3, color: [f32; 3], reach: f32) {
        if self.is_on() {
            let color = color.map(|channel| channel * OWN_STRENGTH);
            self.own.push(Wanted { owner: Owner::Plugin(id), lamp: Lamp { at: single(at), reach, color, shade: 1.0, own: 0, opening: None } });
        }
    }

    pub fn cast(&mut self, target: Target, caster: Caster) -> u16 {
        if self.is_on() { self.casters.offer(target, caster) } else { 0 }
    }

    pub fn dim(&mut self, color: u32) {
        if let Some(mood) = self.mood.as_mut().filter(|_| !self.keeps_ambient) {
            *mood = mood.dimmed(color);
        }
    }

    pub fn look_from(&mut self, projection: Projection) {
        self.projection = projection;
    }

    pub fn rise(&mut self, room: (i32, u64), map: Option<&FloorMap>) {
        if self.is_on() {
            self.casters.choose();
            for obstacle in &mut self.blocking {
                obstacle.is_drawn = self.casters.number(std::mem::take(&mut obstacle.caster)) > 0;
            }
            self.relief = self.obstacles.follow(room, map, &self.blocking);
        }
    }

    pub fn grade(&self) -> Option<Grade> {
        self.shown.and_then(|mood| mood.grade)
    }

    pub fn add(&mut self, source: Source) {
        if self.mood.is_some_and(|mood| mood.strength > 0.0) {
            self.sources.push(Gathered { source, cell: (0, 0, 0) });
        }
    }

    pub fn open_window(&mut self, middle: DVec3, opening: Opening, pane: u16) {
        if self.is_on() && self.windows.len() < MOST_WINDOWS {
            self.windows.push((middle, opening, pane));
        }
    }

    pub fn block(&mut self, obstacle: Obstacle) {
        if self.is_on() {
            self.blocking.push(obstacle);
        }
    }

    pub fn lighting(&self) -> Option<Lighting> {
        let mood = self.shown?;
        Some(Lighting { projection: self.projection, ambient: mood.ambient, outside: mood.outside, halo: mood.halo, contact: mood.contact })
    }

    fn join(&mut self) {
        joined(&mut self.sources, self.cell);
        while self.sources.len() > MOST_LAMPS && self.cell < LARGEST_CELL {
            self.cell *= 2.0;
            joined(&mut self.sources, self.cell);
        }
        if self.sources.len() < MOST_LAMPS / 4 {
            self.cell = (self.cell / 2.0).max(SMALLEST_CELL);
        }
    }

    pub fn gather(&mut self, shown: Option<[f32; 2]>) {
        let Some(mood) = self.mood.map(|mood| if self.windows.is_empty() { mood } else { mood.with_windows() }) else { return };
        let before = self.shown.unwrap_or(mood);
        let now = before.toward(&mood, self.dt);
        self.join();
        let tile = self.projection.axes[0][0].abs() * std::f32::consts::SQRT_2;
        let projection = self.projection;
        let is_shown = move |lamp: &Lamp| {
            let [x, y] = projection.project(lamp.at);
            let around = lamp.reach * tile;
            shown.is_none_or(|[w, h]| x + around > 0.0 && y + around > 0.0 && x - around < w && y - around < h)
        };
        let furni = self.sources.iter().map(|Gathered { source, .. }| {
            let reach = SHORTEST_REACH + REACH_OF_STRENGTH * source.strength;
            let strength = mood.strength * (0.5 + 0.8 * source.strength);
            let color = source.color.map(|channel| channel * strength);
            Wanted { owner: source.owner, lamp: Lamp { at: single(source.at), reach, color, shade: 0.0, own: 0, opening: None } }
        });
        self.wanted.extend(furni.filter(|next| is_shown(&next.lamp)));
        self.wanted.sort_by(|a, b| b.lamp.reach.total_cmp(&a.lamp.reach));
        self.wanted.splice(0..0, self.own.iter().copied().filter(|next| is_shown(&next.lamp)));
        self.wanted.truncate(MOST_LAMPS);
        self.wanted.iter_mut().take(MOST_SHADED).for_each(|next| next.lamp.shade = 1.0);
        if now.daylight != [0.0; 3] {
            let beams = self.windows.iter().map(|&(middle, opening, pane)| Lamp {
                at: single(middle),
                reach: BEAM_REACH,
                color: now.daylight,
                shade: 1.0,
                own: 0,
                opening: Some(Opening { pane: self.casters.number(pane), ..opening }),
            });
            self.lamps.extend(beams.filter(is_shown));
        }
        let casters = &self.casters;
        let own = |owner| if let Owner::Object(target) = owner { casters.number_of(target) } else { 0 };
        self.glowing.follow(&self.wanted, self.dt, own, &mut self.lamps);
        self.casters.remember(&self.lamps);
        let is_over = now == Mood::PLAIN && mood == Mood::PLAIN && self.own.is_empty() && self.glowing.is_dark();
        self.shown = (!is_over).then_some(now);
    }

    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub fn casters(&self) -> &[Caster] {
        self.casters.chosen()
    }

    pub fn caster_number(&self, offered: u16) -> u8 {
        self.casters.number(offered)
    }

    pub fn relief(&self) -> Option<Arc<Relief>> {
        self.relief.clone()
    }

    pub fn is_on(&self) -> bool {
        self.mood.is_some()
    }

    pub fn surface(&self, surface: Surface) -> Surface {
        if self.is_on() { surface } else { Surface::UNLIT }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::options::RoomLighting;
    use crate::scene::lighting::Air;

    const MOOD: Mood = Mood { ambient: [0.5; 3], strength: 1.0, ..Mood::PLAIN };
    const OWNER: Owner = Owner::Object(Target::Furni(1));
    const ROOM: Projection = Projection { focus: [0.0; 3], at: [0.0; 2], axes: [[32.0, 16.0], [-32.0, 16.0], [0.0, -32.0]] };

    fn lit() -> Lights {
        Lights { mood: Some(MOOD), projection: ROOM, dt: 0.1, ..Lights::default() }
    }

    fn lights(sources: &[(f64, f32)]) -> Lights {
        let mut lights = lit();
        for &(x, strength) in sources {
            lights.add(Source { owner: OWNER, at: DVec3::new(x, 0.0, 1.0), color: [1.0, strength, 0.0], strength });
        }
        lights.gather(None);
        lights
    }

    #[test]
    fn lights_on_top_of_each_other_become_one() {
        assert_eq!(lights(&[(0.0, 1.0), (0.05, 1.0), (4.0, 0.5)]).lamps().len(), 2);
    }

    #[test]
    fn a_floor_full_of_lights_stays_within_the_limit() {
        let many: Vec<(f64, f32)> = (0..2000).map(|i| (f64::from(i) * 0.7, 0.4)).collect();
        let lights = lights(&many);
        assert!((40..=MOST_LAMPS).contains(&lights.lamps().len()), "{}", lights.lamps().len());
    }

    #[test]
    fn the_lights_of_a_plugin_are_never_left_out() {
        let mut lights = lit();
        for x in 0..400 {
            lights.add(Source { owner: OWNER, at: DVec3::new(f64::from(x) * 5.0, 0.0, 1.0), color: [1.0; 3], strength: 1.0 });
        }
        lights.place(1, DVec3::new(-9.0, 0.0, 0.0), [0.5, 0.0, 0.0], 2.0);
        lights.gather(None);
        assert_eq!(lights.wanted[0].lamp.reach, 2.0);
        assert!(lights.lamps().len() <= MOST_LAMPS);
    }

    #[test]
    fn nothing_is_kept_while_the_lights_are_off() {
        let mut lights = Lights::default();
        lights.add(Source { owner: OWNER, at: DVec3::ZERO, color: [1.0; 3], strength: 1.0 });
        lights.block(Obstacle { middle: DVec3::ZERO, half: [0.3; 2], top: 1.0, caster: 0, is_drawn: false });
        lights.gather(None);
        assert!(lights.lamps().is_empty() && lights.blocking.is_empty() && lights.lighting().is_none());
        assert_eq!(lights.surface(Surface::upright([1.0; 3])), Surface::UNLIT);
    }

    #[test]
    fn a_mood_arrives_and_leaves_little_by_little() {
        let air = Air::default();
        let wishes = |lighting| Wishes { lighting, strength: 100, air: &air, has_own_lamps: false, is_slow: false };
        let mut lights = Lights::default();
        let frame = |lights: &mut Lights, lighting| {
            lights.clear();
            lights.start(&wishes(lighting), Some(1), 0.05);
            lights.gather(None);
            lights.lighting().map(|lighting| lighting.ambient[0])
        };
        assert_eq!(frame(&mut lights, RoomLighting::Off), None);
        let first = frame(&mut lights, RoomLighting::Night).expect("they are turning on");
        let second = frame(&mut lights, RoomLighting::Night).expect("they are turning on");
        assert!(first < 1.0 && second < first && second > 0.3, "{first} {second}");
        assert!(frame(&mut lights, RoomLighting::Off).is_some(), "they are turning off");
        for _ in 0..200 {
            frame(&mut lights, RoomLighting::Off);
        }
        assert!(frame(&mut lights, RoomLighting::Off).is_none() && !lights.is_on());
    }
}
