use std::hash::{BuildHasher, Hasher};

use assets::gamedata::Variables;
use ui::layout::Node;

use super::config::property;

const MAX_OBJECTS: usize = 20;
const INITIAL_SIZE: (i32, i32) = (13, 25);
const TAU: f64 = std::f64::consts::PI * 2.0;

fn number(fields: &[&str], index: usize, default: f64) -> f64 {
    fields.get(index).map_or(default, |v| v.trim().parse().unwrap_or(f64::NAN))
}

#[derive(Debug, Clone, PartialEq)]
enum Motion {
    Linear {
        initial: (f64, f64),
        speed: (f64, f64),
    },
    RandomWalk {
        initial: (f64, f64),
        speed: (f64, f64),
        random: (f64, f64),
        interval: f64,
        timer: f64,
        last_change: f64,
        start: (f64, f64),
        target: (f64, f64),
    },
    Spiral {
        start_radius: f64,
        radius: f64,
        angle: f64,
        speed_radius: f64,
        angular_speed: f64,
        center: (f64, f64),
    },
    Animated {
        base: String,
        frames: f64,
        fps: f64,
        elapsed: f64,
        started: f64,
        resets: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Mover {
    id: usize,
    motion: Motion,
    uri: String,
    current: (f64, f64),
    position: (f64, f64),
    size: (i32, i32),
}

fn step(m: &mut Mover, ms: f64, bounds: Bounds, random: &mut Random, loaded: Option<(i32, i32)>) -> bool {
    let out_of_bounds = |speed: (f64, f64), x: f64, y: f64, size: (i32, i32)| {
        (speed.0 > 0.0 && x > bounds.width as f64)
            || (speed.0 < 0.0 && x + (size.0 as f64) < 0.0)
            || (speed.1 > 0.0 && y > bounds.height as f64)
            || (speed.1 < 0.0 && y + (size.1 as f64) < 0.0)
    };
    match &mut m.motion {
        Motion::Linear { initial, speed } => {
            m.current = (m.current.0 + ms * speed.0, m.current.1 + ms * speed.1);
            m.position = (m.current.0, m.current.1 + bounds.desktop_height as f64);
            if out_of_bounds(*speed, m.position.0, m.position.1, m.size) {
                m.current = *initial;
                return true;
            }
            false
        }
        Motion::RandomWalk { initial, speed, random: range, interval, timer, last_change, start, target } => {
            *timer += ms;
            if *timer - *last_change > *interval {
                *start = *target;
                *target = ((random.unit() * 2.0 - 1.0) * range.0, (random.unit() * 2.0 - 1.0) * range.1);
                *last_change = *timer;
            }
            let a = (*timer - *last_change) / *interval;
            let lerp = |from: f64, to: f64| a * (to - from) + from;
            m.current.0 += ms / 1000.0 * (speed.0 + lerp(start.0, target.0));
            m.current.1 += ms / 1000.0 * (speed.1 + lerp(start.1, target.1));
            m.position = m.current;
            if out_of_bounds(*speed, m.position.0, m.position.1, m.size) {
                m.current = *initial;
                return true;
            }
            false
        }
        Motion::Spiral { start_radius, radius, angle, speed_radius, angular_speed, center } => {
            let r = if *radius == 0.0 { 1e-4 } else { *radius };
            let ratio = *start_radius / r;
            let shrink = 1.0 + *start_radius / r / 8.0;
            *radius += ms * *speed_radius;
            *angle += ms * *angular_speed * ratio;
            let mut reset = false;
            if let Some(image) = loaded {
                if *radius <= 0.0 {
                    *radius = *start_radius;
                    m.size = image;
                    reset = true;
                }
                if *radius > *start_radius {
                    *radius = 0.0;
                    m.size = (0, 0);
                    reset = true;
                }
            }
            if *angle < 0.0 {
                *angle = TAU;
            }
            if *angle > TAU {
                *angle = 0.0;
            }
            m.position = (center.0 + angle.sin() * *radius, center.1 + angle.cos() * *radius);
            if let Some(image) = loaded {
                m.size = ((image.0 as f64 / shrink) as i32, (image.1 as f64 / shrink) as i32);
            }
            reset
        }
        Motion::Animated { base, frames, fps, elapsed, started, resets } => {
            if *fps <= 0.0 || *frames <= 0.0 {
                return false;
            }
            let frame_ms = 1000.0 / *fps;
            let since = *elapsed - *started;
            let mut frame = *frames - 1.0;
            if !resets.is_empty() {
                if since < *frames * frame_ms {
                    frame = (since / frame_ms).trunc();
                }
            } else {
                frame = (*elapsed / frame_ms).trunc() % *frames;
            }
            m.uri = format!("{base}{}.png", frame as i64 + 1);
            *elapsed += ms;
            false
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub width: i32,
    pub height: i32,
    pub desktop_height: i32,
}

#[derive(Debug, Default)]
struct Random(u64);

impl Random {
    fn unit(&mut self) -> f64 {
        if self.0 == 0 {
            self.0 = std::collections::hash_map::RandomState::new().build_hasher().finish() | 1;
        }
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn parse(id: usize, data: &str, library: &str) -> Option<Mover> {
    let f: Vec<&str> = data.split(';').collect();
    if f.len() < 2 {
        return None;
    }
    let name = f[0];
    let reception = format!("{library}reception/{name}.png");
    let pair = |a: usize, b: usize| (number(&f, a, 0.0), number(&f, b, 0.0));
    let (motion, uri, position) = match f[1] {
        "line" => (Motion::Linear { initial: pair(2, 3), speed: pair(4, 5) }, reception, pair(2, 3)),
        "randomwalk" => {
            let motion = Motion::RandomWalk {
                initial: pair(2, 3),
                speed: pair(4, 5),
                random: pair(6, 7),
                interval: number(&f, 8, 1.0),
                timer: 0.0,
                last_change: 0.0,
                start: (0.0, 0.0),
                target: (0.0, 0.0),
            };
            (motion, format!("{library}{name}.png"), pair(2, 3))
        }
        "spiral" => {
            let start_radius = number(&f, 2, 0.0);
            let motion = Motion::Spiral {
                start_radius,
                radius: start_radius,
                angle: number(&f, 3, 0.0),
                speed_radius: number(&f, 4, 0.0),
                angular_speed: number(&f, 5, 0.0),
                center: pair(6, 7),
            };
            (motion, reception, (0.0, 0.0))
        }
        "animated" => {
            let base = format!("{library}reception/{name}");
            let resets = f.get(6).copied().unwrap_or_default().split(',').map(str::to_string).collect();
            let motion = Motion::Animated { base, frames: number(&f, 2, 0.0), fps: number(&f, 3, 1.0), elapsed: 0.0, started: 0.0, resets };
            (motion, String::new(), pair(4, 5))
        }
        _ => return None,
    };
    Some(Mover { id, motion, uri, current: position, position, size: INITIAL_SIZE })
}

#[derive(Debug, Default)]
pub struct Movers {
    list: Vec<Mover>,
    sources: Vec<String>,
    random: Random,
}

impl Movers {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn renew(&mut self, variables: &Variables, code: &str) {
        let mut renewed = Self::default();
        renewed.initialize(variables, code);
        if renewed.sources != self.sources {
            *self = renewed;
        }
    }

    pub fn initialize(&mut self, variables: &Variables, code: &str) {
        if !self.list.is_empty() {
            return;
        }
        let library = property(variables, "image.library.url");
        for id in 1..=MAX_OBJECTS {
            let key = if code.is_empty() { format!("landing.view.bgobject.{id}") } else { format!("landing.view.{code}.bgobject.{id}") };
            let data = property(variables, &key);
            if !data.is_empty() {
                self.list.extend(parse(id, &data, &library));
                self.sources.push(format!("{id};{library};{data}"));
            }
        }
    }

    pub fn update(&mut self, ms: f64, bounds: Bounds, image: impl Fn(&str) -> Option<(i32, i32)>) {
        for i in 0..self.list.len() {
            if let Some(size) = image(&self.list[i].uri)
                && !matches!(self.list[i].motion, Motion::Spiral { .. })
            {
                self.list[i].size = size;
            }
            let loaded = image(&self.list[i].uri);
            if step(&mut self.list[i], ms, bounds, &mut self.random, loaded) {
                let id = self.list[i].id.to_string();
                for mover in &mut self.list {
                    if let Motion::Animated { elapsed, started, resets, .. } = &mut mover.motion
                        && resets.contains(&id)
                    {
                        *started = *elapsed;
                    }
                }
            }
        }
    }

    pub fn nodes(&self, template: &Node) -> impl Iterator<Item = Node> + '_ {
        let template = template.clone();
        self.list.iter().map(move |m| {
            let mut node = template.clone();
            node.rect.x = m.position.0.floor() as i32;
            node.rect.y = m.position.1.floor() as i32;
            node.rect.w = m.size.0;
            node.rect.h = m.size.1;
            node.vars.insert("asset_uri".into(), m.uri.as_str().into());
            node
        })
    }

    pub fn place(&self, nodes: &mut [Node]) {
        for (node, m) in nodes.iter_mut().zip(&self.list) {
            node.rect.x = m.position.0.floor() as i32;
            node.rect.y = m.position.1.floor() as i32;
            node.rect.w = m.size.0;
            node.rect.h = m.size.1;
            if node.var("asset_uri") != Some(m.uri.as_str()) {
                node.vars.insert("asset_uri".into(), m.uri.as_str().into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Bounds = Bounds { width: 800, height: 600, desktop_height: 600 };

    fn movers(text: &str) -> Movers {
        let mut movers = Movers::default();
        movers.initialize(&Variables::parse(text), "");
        movers
    }

    #[test]
    fn what_falls_only_begins_again_when_it_changes() {
        let text = "image.library.url=https://img/\nlanding.view.bgobject.2=cloud;line;0;-100;0.1;0\n";
        let mut m = movers(text);
        m.update(1000.0, Bounds { width: 800, height: 600, desktop_height: 600 }, |_| None);
        let moved = m.list[0].position;
        m.renew(&Variables::parse(&format!("{text}other=1\n")), "");
        assert_eq!(m.list[0].position, moved);
        m.renew(&Variables::parse("landing.view.bgobject.2=\n"), "");
        assert!(m.is_empty());
    }

    #[test]
    fn random_walk_falls_and_restarts_below_the_view() {
        let mut m = movers("image.library.url=https://img/\nlanding.view.bgobject.1=flake;randomwalk;50;-20;0;50;0;0;500\n");
        assert_eq!(m.list[0].uri, "https://img/flake.png");
        m.update(1000.0, BOUNDS, |_| None);
        assert_eq!(m.list[0].position, (50.0, 30.0));
        for _ in 0..13 {
            m.update(1000.0, BOUNDS, |_| None);
        }
        assert_eq!(m.list[0].position, (50.0, 30.0));
    }

    #[test]
    fn linear_objects_move_from_the_bottom_of_the_desktop() {
        let mut m = movers("image.library.url=https://img/\nlanding.view.bgobject.2=cloud;line;0;-100;0.1;0\n");
        assert_eq!(m.list[0].uri, "https://img/reception/cloud.png");
        m.update(100.0, BOUNDS, |_| None);
        assert_eq!(m.list[0].position, (10.0, 500.0));
    }

    #[test]
    fn animations_restart_when_a_listed_object_resets() {
        let mut m = movers(
            "image.library.url=https://img/\nlanding.view.bgobject.1=a;animated;3;10;5;5;2\nlanding.view.bgobject.2=b;line;900;0;1;0\n",
        );
        m.update(150.0, BOUNDS, |_| None);
        assert_eq!(m.list[0].uri, "https://img/reception/a1.png");
        m.update(100.0, BOUNDS, |_| None);
        assert_eq!(m.list[0].uri, "https://img/reception/a1.png");
    }
}
