use proto::messages::{MovePoint, WiredFurniMove, WiredMovements};
use proto::wire::{Reader, Writer};

use super::super::special::Stuff;
use super::super::wired_menu::{STATE, X, Y};
use super::{DemoRoom, Sink};
use crate::modules::game_wired::variables::TARGET_FURNI;

const STACK_STEP: f64 = 0.5;
const STACKING_TILE: &str = "tile_stackmagic";
const ALTITUDE: &str = "-123";
const ROTATION: &str = "-122";
const HUNDREDTHS: f64 = 100.0;
const SLIDE_MS: i32 = 200;
const NORTH: i32 = 0;
const EAST: i32 = 2;

const FIRST_ID: i32 = 1000;
pub const FIRST_LENT_ID: i32 = i32::MAX - 65535;

#[derive(Clone)]
pub struct Furni {
    pub type_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: f64,
    pub dir: i32,
    pub state: String,
    pub width: i32,
    pub length: i32,
    pub sit: bool,
    pub lay: bool,
    pub stand: bool,
    pub height: f64,
    pub extra: i32,
    pub stuff: super::super::special::Stuff,
    pub is_lent: bool,
    pub is_stacking_tile: bool,
}

impl Furni {
    pub fn of(f: &assets::gamedata::FurniType, x: i32, y: i32, z: f64, dir: i32, state: &str) -> Self {
        Self {
            type_id: f.id,
            x,
            y,
            z,
            dir,
            state: state.to_string(),
            width: f.xdim.max(1) as i32,
            length: f.ydim.max(1) as i32,
            sit: f.cansiton,
            lay: f.canlayon,
            stand: f.canstandon,
            height: f.height,
            extra: 0,
            stuff: super::super::special::Stuff::Legacy,
            is_lent: false,
            is_stacking_tile: f.classname.starts_with(STACKING_TILE),
        }
    }
}

impl Furni {
    fn size(&self) -> (i32, i32) {
        if self.dir % 4 == 2 { (self.length, self.width) } else { (self.width, self.length) }
    }

    pub fn covers(&self, x: i32, y: i32) -> bool {
        let (w, l) = self.size();
        (self.x..self.x + w).contains(&x) && (self.y..self.y + l).contains(&y)
    }

    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let ((w, l), (left, top)) = (self.size(), (self.x, self.y));
        (top..top + l).flat_map(move |y| (left..left + w).map(move |x| (x, y)))
    }
}

impl DemoRoom {
    pub(super) fn seat(&self, x: i32, y: i32) -> Option<&Furni> {
        self.furni.iter().find(|f| f.covers(x, y) && (f.sit || f.lay))
    }

    pub fn stacked(mut self, layers: usize) -> Self {
        let base = self.furni.len();
        for layer in 1..layers {
            for i in 0..base {
                let mut f = self.furni[i].clone();
                f.z += f.height.max(STACK_STEP) * layer as f64;
                self.furni.push(f);
            }
        }
        self
    }

    pub fn object(w: &mut Writer, i: usize, f: &Furni) {
        w.int(Self::id_at(i, f)).int(f.type_id).int(f.x).int(f.y).int(f.dir).str(&f.z.to_string()).str(&f.height.to_string()).int(f.extra);
        f.stuff.write(w, &f.state);
        w.int(-1).int(2).int(1);
    }

    fn id_at(index: usize, furni: &Furni) -> i32 {
        index as i32 + if furni.is_lent { FIRST_LENT_ID } else { FIRST_ID }
    }

    pub fn recolor(&mut self, id: i32, scope: i32, channels: [i16; 3]) -> Vec<i32> {
        let Some(first) = self.furni.get(Self::index(id)) else { return Vec::new() };
        let (kind, color) = (first.type_id, first.stuff.channels().map(|color| color.map(str::to_owned)));
        let mut painted = Vec::new();
        for (index, furni) in self.furni.iter_mut().enumerate() {
            let (its_id, its_color) = (Self::id_at(index, furni), furni.stuff.channels().map(|color| color.map(str::to_owned)));
            let is_alike = match scope {
                1 => its_color == color,
                2 => furni.type_id == kind,
                3 => furni.type_id == kind && its_color == color,
                _ => its_id == id,
            };
            if is_alike && its_color.is_some() {
                furni.stuff.paint(channels);
                painted.push(its_id);
            }
        }
        painted
    }

    pub(in super::super) fn index(id: i32) -> usize {
        (id - if id >= FIRST_LENT_ID { FIRST_LENT_ID } else { FIRST_ID }).max(0) as usize
    }

    pub fn find(&self, type_id: i32) -> Option<i32> {
        self.furni.iter().position(|f| f.type_id == type_id).map(|i| 1000 + i as i32)
    }

    pub fn is_kind(&self, id: i32, type_id: i32) -> bool {
        self.furni.get(Self::index(id)).is_some_and(|f| f.type_id == type_id)
    }

    pub fn position(&self, id: i32) -> Option<(i32, i32)> {
        self.furni.get(Self::index(id)).map(|f| (f.x, f.y))
    }

    pub fn stuff_mut(&mut self, id: i32) -> Option<&mut super::super::special::Stuff> {
        self.furni.get_mut(Self::index(id)).map(|f| &mut f.stuff)
    }

    pub fn set_state(&mut self, id: i32, state: &str) {
        if let Some(furni) = self.furni.get_mut(Self::index(id)) {
            furni.state = state.to_string();
        }
    }

    pub fn use_furni(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(f) = self.furni.get_mut(Self::index(id)) else { return Ok(()) };
        f.state = if f.state == "0" { "1".into() } else { "0".into() };
        let state = f.state.clone();
        let stuff = f.stuff.clone();
        if let Stuff::Ints(&[_, x, y, width, length, _, _, invert]) = stuff {
            return out.send("AreaHide", |w| {
                w.int(id).bool(state != "0").int(x).int(y).int(width).int(length).bool(invert != 0);
            });
        }
        out.send("ObjectDataUpdate", |w| {
            w.str(&id.to_string());
            if stuff.keeps_its_data_on_use() {
                stuff.write(w, &state);
            } else {
                w.int(0).str(&state);
            }
        })
    }

    pub fn place_lent(&mut self, out: &mut impl Sink, kind: &assets::gamedata::FurniType, stuff: Stuff, (x, y, dir): (i32, i32, i32)) -> Result<(), String> {
        let furni = Furni { is_lent: true, stuff, ..Furni::of(kind, x, y, self.top(x, y), dir, "0") };
        if !self.takes(&furni, None) {
            return Ok(());
        }
        self.furni.push(furni);
        let index = self.furni.len() - 1;
        self.wired.arrived(FIRST_LENT_ID + index as i32, kind.id, &kind.classname);
        let f = &self.furni[index];
        out.send("ObjectAdd", |w| {
            Self::object(w, index, f);
            w.str("Demo");
        })?;
        self.send_heights(out, f)
    }

    pub fn move_furni(&mut self, out: &mut impl Sink, id: i32, x: i32, y: i32, dir: i32) -> Result<(), String> {
        let i = Self::index(id);
        let Some(f) = self.furni.get(i) else { return Ok(()) };
        let z = if f.is_stacking_tile { f.z } else { self.top_without(x, y, Some(i)) };
        let moved = Furni { x, y, dir, z, ..f.clone() };
        if self.me == (x, y) || !self.takes(&moved, Some(i)) {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.furni[i], moved);
        let f = &self.furni[i];
        out.send("ObjectUpdate", |w| Self::object(w, i, f))?;
        self.send_heights(out, &before)?;
        self.send_heights(out, f)
    }

    pub fn obey_the_wired(&mut self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let (Ok(TARGET_FURNI), Ok(id), Ok(variable), Ok(value)) = (r.int(), r.int(), r.string(), r.int()) else { return Ok(()) };
        let i = Self::index(id);
        let Some((x, y)) = self.furni.get(i).map(|furni| (furni.x, furni.y)) else { return Ok(()) };
        let to = match variable.as_str() {
            X => (value, y),
            Y => (x, value),
            STATE => {
                self.set_state(id, &value.to_string());
                return out.send("ObjectDataUpdate", |w| {
                    w.str(&id.to_string()).int(0).str(&value.to_string());
                });
            }
            _ => (x, y),
        };
        if self.map.get(to.0, to.1) < 0 {
            return Ok(());
        }
        let top = self.top(to.0, to.1);
        let furni = &mut self.furni[i];
        let source = MovePoint { x, y, z: furni.z };
        match variable.as_str() {
            X | Y => (furni.x, furni.y, furni.z) = (to.0, to.1, top),
            ALTITUDE => furni.z = f64::from(value) / HUNDREDTHS,
            ROTATION => (furni.dir, furni.z) = (if value == 0 { NORTH } else { EAST }, top),
            _ => return Ok(()),
        }
        let moved = WiredFurniMove {
            source,
            target: MovePoint { x: furni.x, y: furni.y, z: furni.z },
            furni_id: id,
            animation_time: SLIDE_MS,
            rotation: furni.dir,
            overshooting_distance: None,
            curve_strength: None,
        };
        let moves = WiredMovements { furni_moves: vec![moved], ..WiredMovements::default() };
        out.send("WiredMovements", |w| moves.write(w))
    }

    pub fn pickup(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(f) = self.furni.get_mut(Self::index(id)) else { return Ok(()) };
        let before = f.clone();
        f.x = -100;
        out.send("ObjectRemove", |w| {
            w.str(&id.to_string()).bool(false).int(1).int(0).bool(false);
        })?;
        self.send_heights(out, &before)
    }
}
