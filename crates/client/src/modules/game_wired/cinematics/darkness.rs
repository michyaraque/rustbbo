use std::f64::consts::FRAC_1_SQRT_2;

use proto::messages::{CinematicDarkness, CinematicLight, RoomObjectRef};
use render::{Darkness, Spotlight};
use ui::animation::Tween;
use ui::animation::easing::Easing;

use crate::engine::pick::Target;
use crate::wired::cinematic::Lit;

const QUICK_S: f64 = 0.2;
const SMOOTH_S: f64 = 1.0;
const FULL: f64 = 1.0;
const FLOOR: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shape {
    #[default]
    Circle,
    Floor,
    Object,
    Objects,
}

impl From<i32> for Shape {
    fn from(code: i32) -> Self {
        match code {
            1 => Self::Floor,
            2 => Self::Object,
            3 => Self::Objects,
            _ => Self::Circle,
        }
    }
}

fn inner(edge: i32) -> f64 {
    match edge {
        0 => 224.0,
        1 => 64.0,
        _ => 0.0,
    }
}

#[derive(Debug, Clone, Copy)]
struct Value {
    now: f64,
    tween: Option<Tween>,
}

impl Value {
    fn at(now: f64) -> Self {
        Self { now, tween: None }
    }

    fn glide(&mut self, to: f64, seconds: f64) {
        self.tween = Some(Tween::new(self.now, to, seconds).with_easing(Easing::Linear));
    }

    fn hold(&mut self) {
        self.tween = None;
    }

    fn advance(&mut self, seconds: f64) {
        if let Some(tween) = &mut self.tween {
            let (now, done) = tween.advance(seconds);
            self.now = now;
            if done {
                self.tween = None;
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub location: [f64; 2],
    pub middle: Option<[f64; 2]>,
}

#[derive(Debug)]
pub struct Dark {
    pub target: RoomObjectRef,
    shape: Shape,
    opacity: Value,
    radius: Value,
    vertical: Value,
    inner: Value,
    offset: [Value; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct View {
    pub origin: [f64; 2],
    pub scale: f64,
    pub unit: f64,
}

impl Dark {
    pub fn update(
        current: Option<Self>,
        order: &CinematicDarkness,
        anchor: impl Fn(RoomObjectRef) -> Option<Anchor>,
        unit: f64,
    ) -> Option<Self> {
        let seconds = if order.smooth { SMOOTH_S } else { QUICK_S };
        let Some(light) = &order.light else {
            let mut dark = current?;
            dark.lift(seconds);
            return Some(dark);
        };
        let mut dark = current.unwrap_or_else(|| Self::new(light));
        dark.focus(light, seconds, anchor, unit);
        Some(dark)
    }

    fn new(light: &CinematicLight) -> Self {
        Self {
            target: light.target,
            shape: Shape::default(),
            opacity: Value::at(0.0),
            radius: Value::at(0.0),
            vertical: Value::at(0.0),
            inner: Value::at(0.0),
            offset: [Value::at(0.0); 2],
        }
    }

    pub fn lift(&mut self, seconds: f64) {
        for value in [&mut self.radius, &mut self.vertical, &mut self.inner] {
            value.hold();
        }
        self.opacity.glide(0.0, seconds);
        for offset in &mut self.offset {
            offset.glide(0.0, seconds);
        }
    }

    pub fn lift_quickly(&mut self) {
        self.lift(QUICK_S);
    }

    fn focus(&mut self, light: &CinematicLight, seconds: f64, anchor: impl Fn(RoomObjectRef) -> Option<Anchor>, unit: f64) {
        let hidden = self.opacity.now == 0.0;
        let before = if hidden { None } else { anchor(self.target).map(|a| self.center(a, unit)) };
        self.target = light.target;
        self.shape = light.shape.into();
        self.offset = [Value::at(0.0); 2];
        let vertical = if self.shape == Shape::Circle { FULL } else { FLOOR };
        let shown = [(&mut self.radius, f64::from(light.radius)), (&mut self.vertical, vertical), (&mut self.inner, inner(light.edge))];
        for (value, to) in shown {
            if hidden {
                value.now = to;
            }
            value.glide(to, seconds);
        }
        if let (Some(from), Some(to)) = (before, anchor(self.target).map(|a| self.center(a, unit))) {
            self.offset = [0, 1].map(|i| Value::at((from[i] - to[i]) / unit));
        }
        for offset in &mut self.offset {
            offset.glide(0.0, seconds);
        }
        self.opacity.glide(f64::from(light.amount_percent) / 100.0, seconds);
    }

    pub fn advance(&mut self, seconds: f64) -> bool {
        let moving = self.opacity.tween.is_some();
        let [x, y] = &mut self.offset;
        for value in [&mut self.opacity, &mut self.radius, &mut self.vertical, &mut self.inner, x, y] {
            value.advance(seconds);
        }
        !moving || self.opacity.tween.is_some() || self.opacity.now != 0.0
    }

    fn center(&self, anchor: Anchor, unit: f64) -> [f64; 2] {
        let lift = self.vertical.now * 2.0 - 1.0;
        let middle = anchor.middle.unwrap_or_default();
        [0, 1].map(|i| anchor.location[i] + middle[i] * lift + self.offset[i].now * unit)
    }

    fn radius(&self, unit: f64) -> f64 {
        self.radius.now * unit * FRAC_1_SQRT_2
    }

    pub fn filter(&self, anchor: Option<Anchor>, view: View) -> Darkness {
        let light = anchor.map(|a| {
            let [x, y] = self.center(a, view.unit);
            let radius = self.radius(view.unit) * view.scale.abs();
            Spotlight {
                center: [(view.origin[0] + x * view.scale) as f32, (view.origin[1] + y * view.scale) as f32],
                radii: [radius as f32, (radius * self.vertical.now) as f32],
                inner: self.inner.now as f32,
            }
        });
        Darkness { opacity: self.opacity.now as f32, light }
    }

    pub fn lit(&self, target: Option<Target>, anchor: Option<Anchor>, unit: f64) -> Option<Lit> {
        match self.shape {
            Shape::Circle | Shape::Floor => None,
            Shape::Object => Some(Lit::Only(target?)),
            Shape::Objects => Some(Lit::Around {
                center: self.center(anchor?, unit),
                radius: self.radius(unit),
                vertical: self.vertical.now,
                inner: self.inner.now,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::RoomObjectCategory;

    use super::*;

    const UNIT: f64 = 64.0;

    fn anchor(object: RoomObjectRef) -> Option<Anchor> {
        (object.id > 0).then(|| Anchor { location: [f64::from(object.id) * 100.0, 0.0], middle: Some([0.0, -30.0]) })
    }

    fn order(id: i32, shape: i32) -> CinematicDarkness {
        let target = RoomObjectRef { category: RoomObjectCategory::User, id };
        CinematicDarkness { light: Some(CinematicLight { amount_percent: 80, radius: 2, shape, edge: 0, target }), smooth: true }
    }

    fn view() -> View {
        View { origin: [500.0, 300.0], scale: 2.0, unit: UNIT }
    }

    #[test]
    fn the_spotlight_stands_on_the_target_and_fades_in() {
        let mut dark = Dark::update(None, &order(1, 0), anchor, UNIT).unwrap();
        assert!(dark.advance(0.5));
        let shown = dark.filter(anchor(dark.target), view());
        let light = shown.light.unwrap();
        assert_eq!((shown.opacity, light.center, light.inner), (0.4, [700.0, 240.0], 224.0));
        assert!((light.radii[0] - 181.02).abs() < 0.01 && light.radii[0] == light.radii[1]);
        assert_eq!(dark.filter(None, view()).light, None);
    }

    #[test]
    fn a_new_target_is_reached_from_the_old_place() {
        let mut dark = Dark::update(None, &order(1, 1), anchor, UNIT).unwrap();
        dark.advance(1.0);
        let mut dark = Dark::update(Some(dark), &order(3, 1), anchor, UNIT).unwrap();
        assert_eq!(dark.center(anchor(dark.target).unwrap(), UNIT), [100.0, 0.0]);
        dark.advance(0.5);
        assert_eq!(dark.center(anchor(dark.target).unwrap(), UNIT), [200.0, 0.0]);
    }

    #[test]
    fn removing_the_darkness_ends_it() {
        let lift = CinematicDarkness { light: None, smooth: false };
        assert!(Dark::update(None, &lift, anchor, UNIT).is_none());
        let mut dark = Dark::update(None, &order(1, 2), anchor, UNIT).unwrap();
        dark.advance(1.0);
        assert_eq!(dark.lit(Some(Target::Unit(1)), None, UNIT), Some(Lit::Only(Target::Unit(1))));
        let mut dark = Dark::update(Some(dark), &lift, anchor, UNIT).unwrap();
        assert!(dark.advance(0.1));
        assert!(!dark.advance(0.1));
    }
}
