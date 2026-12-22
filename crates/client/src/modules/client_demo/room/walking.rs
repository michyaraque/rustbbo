use super::super::path::{Grid, find};
use super::layout::FLOOR_SIT;
use super::{DemoRoom, Sink};

#[derive(Clone, Default)]
pub(super) enum Posture {
    #[default]
    Stand,
    Sit(f64, bool),
    Lay(f64),
}

impl Grid for DemoRoom {
    fn height(&self, x: i32, y: i32) -> Option<f64> {
        let h = self.map.get(x, y);
        (h >= 0).then_some(h as f64)
    }

    fn walkable(&self, x: i32, y: i32, goal: (i32, i32)) -> bool {
        if self.map.get(x, y) < 0 {
            return false;
        }
        self.furni.iter().filter(|f| f.covers(x, y)).all(|f| f.stand || ((f.sit || f.lay) && goal == (x, y)))
    }
}

pub fn direction(dx: i32, dy: i32) -> i32 {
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

impl DemoRoom {
    pub fn walk_to(&mut self, x: i32, y: i32) {
        if let Some(path) = find(self, self.me, (x, y)) {
            self.path = path.into();
            self.arriving = false;
            self.posture = Posture::Stand;
        }
    }

    pub fn set_posture(&mut self, out: &mut impl Sink, sit: bool) -> Result<(), String> {
        if !self.path.is_empty() || self.seat(self.me.0, self.me.1).is_some() {
            return Ok(());
        }
        self.posture = if sit { Posture::Sit(FLOOR_SIT, true) } else { Posture::Stand };
        if sit {
            self.facing -= self.facing % 2;
        }
        self.status(out, None)
    }

    pub fn look_at(&mut self, out: &mut impl Sink, x: i32, y: i32) -> Result<(), String> {
        if !self.path.is_empty() || (x, y) == self.me {
            return Ok(());
        }
        self.facing = direction(x - self.me.0, y - self.me.1);
        self.status(out, None)
    }

    pub fn show_sign(&mut self, out: &mut impl Sink, sign: i32) -> Result<(), String> {
        self.sign = Some(sign);
        self.status(out, None)?;
        self.sign = None;
        Ok(())
    }

    pub(super) fn status(&self, out: &mut impl Sink, next: Option<(i32, i32)>) -> Result<(), String> {
        let (x, y) = self.me;
        let mut status = String::from("/");
        let dir = match next {
            Some((nx, ny)) => {
                status.push_str(&format!("mv {nx},{ny},{}/", self.floor(nx, ny)));
                direction(nx - x, ny - y)
            }
            None => self.facing,
        };
        match self.posture {
            Posture::Sit(h, up) => status.push_str(&format!("sit {h}{}/", if up { " 1" } else { "" })),
            Posture::Lay(h) => status.push_str(&format!("lay {h}/")),
            Posture::Stand => {}
        }
        if let Some(sign) = self.sign {
            status.push_str(&format!("sign {sign}/"));
        }
        let z = self.floor(x, y);
        out.send("UserUpdate", |w| {
            w.int(1).int(0).int(x).int(y).str(&z.to_string()).int(dir).int(dir).int(0).str(&status).int(0);
        })
    }

    fn arrive(&mut self) {
        let (x, y) = self.me;
        let Some(seat) = self.seat(x, y) else { return };
        let (facing, sit, height, z) = (seat.dir, seat.sit, seat.height, seat.z);
        self.facing = facing;
        self.posture = if sit { Posture::Sit(z + height - self.floor(x, y), false) } else { Posture::Lay(z + height - self.floor(x, y)) };
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.rollers.tick(out, &mut self.furni)?;
        self.tick_showcase(out)?;
        self.crowd.tick(out)?;
        let Some(next) = self.path.pop_front() else {
            if std::mem::take(&mut self.arriving) {
                self.arrive();
                self.status(out, None)?;
            }
            return Ok(());
        };
        self.facing = direction(next.0 - self.me.0, next.1 - self.me.1);
        self.status(out, Some(next))?;
        self.me = next;
        self.arriving = self.path.is_empty();
        Ok(())
    }
}
