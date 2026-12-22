use proto::wire::Writer;

use super::{DemoRoom, Sink};

const STACK_STEP: f64 = 0.5;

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
        }
    }
}

impl Furni {
    pub fn covers(&self, x: i32, y: i32) -> bool {
        let (w, l) = if self.dir % 4 == 2 { (self.length, self.width) } else { (self.width, self.length) };
        (self.x..self.x + w).contains(&x) && (self.y..self.y + l).contains(&y)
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
        w.int(1000 + i as i32).int(f.type_id).int(f.x).int(f.y).int(f.dir).str(&f.z.to_string()).str(&f.height.to_string()).int(f.extra);
        f.stuff.write(w, &f.state);
        w.int(-1).int(2).int(1);
    }

    pub(super) fn index(id: i32) -> usize {
        (id - 1000).max(0) as usize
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
        out.send("ObjectDataUpdate", |w| {
            w.str(&id.to_string());
            if stuff.keeps_its_data_on_use() {
                stuff.write(w, &state);
            } else {
                w.int(0).str(&state);
            }
        })
    }

    pub fn move_furni(&mut self, out: &mut impl Sink, id: i32, x: i32, y: i32, dir: i32) -> Result<(), String> {
        let i = Self::index(id);
        let Some(f) = self.furni.get(i) else { return Ok(()) };
        let moved = Furni { x, y, dir, z: self.floor(x, y), ..f.clone() };
        let blocked =
            self.map.get(x, y) < 0 || self.me == (x, y) || self.furni.iter().enumerate().any(|(j, o)| j != i && o.covers(x, y) && !o.stand);
        if blocked {
            return Ok(());
        }
        self.furni[i] = moved;
        let f = &self.furni[i];
        out.send("ObjectUpdate", |w| Self::object(w, i, f))
    }

    pub fn pickup(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(f) = self.furni.get_mut(Self::index(id)) else { return Ok(()) };
        f.x = -100;
        out.send("ObjectRemove", |w| {
            w.str(&id.to_string()).bool(false).int(1).int(0).bool(false);
        })
    }
}
