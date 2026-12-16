use assets::gamedata::Furnidata;
use proto::wire::Writer;
use room::heightmap::FloorMap;

pub trait Sink {
    fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String>;
}

pub const MODEL: &str = "xxxxxxxxxxxxx\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxx0000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx111100000\rxxxx222200000\rxxxx222200000\rxxxxxxxxxxxxx\r";

const FURNI: &[(&str, i32, i32, f64, i32, &str)] = &[
    ("chair_norja", 6, 3, 0.0, 2, "0"),
    ("chair_norja*2", 8, 3, 0.0, 6, "0"),
    ("table_norja_med", 7, 3, 0.0, 0, "0"),
    ("sofa_norja", 10, 6, 0.0, 6, "0"),
    ("bed_polyfon", 5, 1, 0.0, 4, "0"),
    ("plant_big_cactus", 12, 1, 0.0, 0, "0"),
    ("rare_dragonlamp*1", 4, 4, 0.0, 2, "1"),
    ("chair_norja*7", 6, 10, 2.0, 2, "0"),
    ("chair_norja*5", 7, 10, 2.0, 2, "0"),
];

const WALL: &[(&str, &str, &str)] = &[
    ("window_skyscraper", ":w=3,2 l=6,58 l", "0"),
    ("hc_wall_lamp", ":w=7,0 l=14,52 r", "1"),
    ("wallmirror", ":w=10,0 l=8,46 r", "0"),
    ("industrialfan", ":w=3,7 l=10,50 l", "1"),
];

#[derive(Clone)]
pub struct DemoRoom {
    map: FloorMap,
    furni: Vec<(i32, i32, i32, f64, i32, String)>,
    wall: Vec<(i32, &'static str, &'static str)>,
    me: (i32, i32),
    facing: i32,
    target: Option<(i32, i32)>,
}

impl DemoRoom {
    pub fn new(furnidata: &Furnidata) -> Self {
        let furni = FURNI
            .iter()
            .filter_map(|&(class, x, y, z, dir, state)| furnidata.find_floor(class).map(|f| (f.id, x, y, z, dir, state.to_string())))
            .collect();
        let wall = WALL.iter().filter_map(|&(class, at, state)| furnidata.find_wall(class).map(|f| (f.id, at, state))).collect();
        Self { map: FloorMap::parse(MODEL, false, -1), furni, wall, me: (3, 5), facing: 2, target: None }
    }

    fn z(&self, x: i32, y: i32) -> f64 {
        self.map.get(x, y).max(0) as f64
    }

    fn walkable(&self, x: i32, y: i32) -> bool {
        self.map.get(x, y) >= 0 && !self.furni.iter().any(|f| f.1 == x && f.2 == y)
    }

    pub fn enter(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.me = (3, 5);
        self.target = None;
        out.send("OpenConnection", |w| {
            w.int(1);
        })?;
        out.send("RoomReady", |w| {
            w.str("model_demo").int(1);
        })?;
        out.send("RoomProperty", |w| {
            w.str("floor").str("111");
        })?;
        out.send("RoomProperty", |w| {
            w.str("wallpaper").str("201");
        })?;
        let (width, height) = (self.map.width as i32, self.map.height as i32);
        out.send("HeightMap", |w| {
            w.int(width).int(width * height);
            for y in 0..height {
                for x in 0..width {
                    let h = self.map.get(x, y);
                    w.short(if h < 0 { -1 } else { (h * 256) as i16 });
                }
            }
        })?;
        out.send("FloorHeightMap", |w| {
            w.bool(false).int(-1).str(MODEL).int(0).int(-1).int(-1).float(0.0);
        })?;
        out.send("Objects", |w| {
            w.int(1).int(1).str("demo");
            w.int(self.furni.len() as i32);
            for (i, (type_id, x, y, z, dir, state)) in self.furni.iter().enumerate() {
                w.int(1000 + i as i32).int(*type_id).int(*x).int(*y).int(*dir).str(&z.to_string()).str("1.0").int(0);
                w.int(0).str(state);
                w.int(-1).int(0).int(1);
            }
        })?;
        out.send("Items", |w| {
            w.int(1).int(1).str("demo");
            w.int(self.wall.len() as i32);
            for (i, (type_id, at, state)) in self.wall.iter().enumerate() {
                w.str(&(2000 + i).to_string()).int(*type_id).str(at).str(state).int(-1).int(0).int(1);
            }
        })?;
        out.send("Users", |w| {
            w.int(2);
            unit(w, 1, "Demo", "Rustbbo", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62", 0, self.me, 2, 1);
            w.str("M").int(0).int(0).str("").str("").int(0).bool(false).str("").str("").int(0).int(0).int(0);
            unit(w, -2, "Bot", "beep", "hr-890-42.hd-600-1.ch-635-73.lg-716-66.sh-735-68", 1, (9, 8), 6, 3);
        })?;
        self.status(out, None)
    }

    pub fn walk_to(&mut self, x: i32, y: i32) {
        self.target = self.walkable(x, y).then_some((x, y));
    }

    fn step(&self) -> Option<(i32, i32)> {
        let (tx, ty) = self.target?;
        let (x, y) = self.me;
        if (x, y) == (tx, ty) {
            return None;
        }
        let (dx, dy) = ((tx - x).signum(), (ty - y).signum());
        [(dx, dy), (dx, 0), (0, dy), (dx, -dy), (-dx, dy)]
            .into_iter()
            .filter(|&(a, b)| (a, b) != (0, 0))
            .map(|(a, b)| (x + a, y + b))
            .find(|&(nx, ny)| self.walkable(nx, ny) && (self.z(nx, ny) - self.z(x, y)).abs() <= 1.5)
    }

    fn status(&self, out: &mut impl Sink, next: Option<(i32, i32)>) -> Result<(), String> {
        let (x, y) = self.me;
        let (dir, mv) = match next {
            Some((nx, ny)) => (direction(nx - x, ny - y), format!("/mv {nx},{ny},{}/", self.z(nx, ny))),
            None => (self.facing, "/".to_string()),
        };
        let z = self.z(x, y);
        out.send("UserUpdate", |w| {
            w.int(1).int(0).int(x).int(y).str(&z.to_string()).int(dir).int(dir).int(0).str(&mv).int(0);
        })
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        if self.target.is_none() {
            return Ok(());
        }
        let next = self.step();
        if let Some((nx, ny)) = next {
            self.facing = direction(nx - self.me.0, ny - self.me.1);
        }
        self.status(out, next)?;
        match next {
            Some(n) => self.me = n,
            None => self.target = None,
        }
        Ok(())
    }

    pub fn reply(&mut self, text: &str, out: &mut impl Sink) -> Result<(), String> {
        let answer = format!("You said: {text}");
        out.send("Chat", |w| {
            w.int(1).str(&answer).int(0).int(0).int(0).int(0);
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn unit(w: &mut Writer, id: i32, name: &str, motto: &str, figure: &str, index: i32, at: (i32, i32), dir: i32, kind: i32) {
    w.int(id).str(name).str(motto).str(figure).int(index).int(at.0).int(at.1).str("0.0").int(dir).int(kind);
}

fn direction(dx: i32, dy: i32) -> i32 {
    match (dx.signum(), dy.signum()) {
        (0, -1) => 0,
        (1, -1) => 1,
        (1, 0) => 2,
        (1, 1) => 3,
        (0, 1) => 4,
        (-1, 1) => 5,
        (-1, 0) => 6,
        _ => 7,
    }
}
