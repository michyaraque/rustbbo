use glam::{DVec2, DVec3};
use room::geometry::RoomGeometry;

const FRAME_MS: f64 = 1000.0 / 60.0;
const MOST_FRAMES: u32 = 6;
const SPEED_DIVISOR: f64 = 12.0;
const ARRIVAL: f64 = 8.0;
const CENTRED_HEIGHT: f64 = 2.0;
const SIDE_MARGIN: (f64, f64) = (0.2, 100.0);
const TOP_MARGIN: (f64, f64) = (0.2, 150.0);
const BOTTOM_MARGIN: (f64, f64) = (0.35, 150.0);
const LEAST_AREA: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Following {
    On,
    Off,
}

pub struct Scene<'a> {
    pub geometry: &'a RoomGeometry,
    pub tiles: (i32, i32, i32, i32),
    pub bounds: [f32; 4],
    pub screen: (i32, i32),
    pub target: DVec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct PerAxis {
    x: bool,
    y: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Camera {
    origin: Option<DVec2>,
    location: DVec2,
    target: Option<DVec2>,
    distance: f64,
    speed: f64,
    keeping_speed: bool,
    scale: f64,
    screen: (i32, i32),
    bounds: [f32; 4],
    followed: Option<DVec3>,
    settled: bool,
    rescaled: bool,
    limited: PerAxis,
    centred: PerAxis,
    clock: f64,
}

struct Aim {
    at: DVec2,
    limited: PerAxis,
    centred: PerAxis,
}

fn margin((share, most): (f64, f64), size: f64) -> f64 {
    (share * size).min(most)
}

fn aim(scene: &Scene) -> Aim {
    let (min_x, min_y, max_x, max_y) = scene.tiles;
    let middle = DVec2::new((f64::from(min_x + max_x) / 2.0 + 0.5).floor(), (f64::from(min_y + max_y) / 2.0 + 0.5).floor());
    let wide = scene.geometry.scale() / std::f64::consts::SQRT_2;
    let tall = wide / 2.0;
    let (w, h) = (f64::from(scene.screen.0), f64::from(scene.screen.1));
    let user = DVec2::new((scene.target.x + 0.5).floor(), (scene.target.y + 0.5).floor()) - middle;
    let turn = DVec2::from_angle(std::f64::consts::FRAC_PI_4);
    let mut at = turn.rotate(user);
    at.y *= tall / wide;
    let half = DVec2::new(w / 2.0 / wide - 1.0, h / 2.0 / tall - 1.0);
    let origin = scene.geometry.screen_point(DVec3::new(middle.x, middle.y, CENTRED_HEIGHT));
    let [left, top, right, bottom] = scene.bounds.map(f64::from);
    let (left, right) =
        ((left - origin.x - scene.geometry.scale() * 0.25) / wide, (right - origin.x + scene.geometry.scale() * 0.25) / wide);
    let (top, bottom) = ((top - origin.y - scene.geometry.scale() * 0.5) / tall, (bottom - origin.y + scene.geometry.scale() * 0.5) / tall);
    let mut height = scene.target.z.floor() + 1.0;
    let (mut limited, mut centred) = (PerAxis::default(), PerAxis::default());
    if ((right - left) * wide).round() < w {
        height = CENTRED_HEIGHT;
        at.x = (right + left) / 2.0;
        centred.x = true;
    } else {
        limited.x = at.x > right - half.x || at.x.min(right - half.x) < left + half.x;
        at.x = at.x.min(right - half.x).max(left + half.x);
    }
    if ((bottom - top) * tall).round() < h {
        height = CENTRED_HEIGHT;
        at.y = (bottom + top) / 2.0;
        centred.y = true;
    } else {
        limited.y = at.y > bottom - half.y || at.y.min(bottom - half.y) < top + half.y;
        at.y = at.y.min(bottom - half.y).max(top + half.y);
        if limited.y {
            at.y /= tall / wide;
        }
    }
    let tile = DVec2::new(turn.x, -turn.y).rotate(at) + middle;
    let snapped = DVec3::new((tile.x * 2.0 + 0.5).floor() / 2.0, (tile.y * 2.0 + 0.5).floor() / 2.0, height);
    Aim { at: scene.geometry.screen_point(snapped), limited, centred }
}

impl Camera {
    pub fn is_placed(&self) -> bool {
        self.origin.is_some()
    }

    pub fn reset(&mut self) {
        self.settled = false;
    }

    pub fn released(&mut self, pan: [f32; 2], scale: f32) {
        if self.target.is_none() {
            self.centred = PerAxis::default();
        }
        self.place(pan, scale);
    }

    pub fn place(&mut self, pan: [f32; 2], scale: f32) {
        if let Some(origin) = self.origin {
            self.location = -DVec2::new(f64::from(pan[0]), f64::from(pan[1])) / f64::from(scale) - origin;
        }
    }

    fn pan(&self) -> Option<[f32; 2]> {
        let at = self.origin? + self.location;
        Some([-at.x as f32, -at.y as f32])
    }

    fn leaves_the_middle(&self, scene: &Scene, pan: DVec2) -> bool {
        let same_screen = self.screen == scene.screen;
        let (w, h) = (f64::from(scene.screen.0), f64::from(scene.screen.1));
        let side = if self.limited.x && same_screen { 0.0 } else { margin(SIDE_MARGIN, w) };
        let (top, bottom) = if self.limited.y && same_screen { (0.0, 0.0) } else { (margin(TOP_MARGIN, h), margin(BOTTOM_MARGIN, h)) };
        let area = DVec2::new((w - side * 2.0).max(LEAST_AREA), (h - (top + bottom)).max(LEAST_AREA));
        let above = if top + bottom > 0.0 { area.y * top / (top + bottom) } else { area.y / 2.0 };
        let tile = DVec3::new((scene.target.x + 0.5).floor(), (scene.target.y + 0.5).floor(), scene.target.z);
        let user = scene.geometry.screen_point(tile) + pan;
        let out_x = user.x < -area.x / 2.0 || user.x > area.x / 2.0;
        let out_y = user.y < -above || user.y > area.y - above;
        (out_x && !self.centred.x) || (out_y && !self.centred.y)
    }

    fn head_for(&mut self, target: DVec2) {
        let current = self.target.unwrap_or_default();
        self.target = Some(target);
        if current != target {
            self.distance = (target - self.location).length();
            self.keeping_speed = true;
        }
    }

    fn arrive(&mut self) {
        if let Some(target) = self.target.take() {
            self.location = target;
        }
    }

    fn advance(&mut self) {
        let Some(target) = self.target else { return };
        if std::mem::take(&mut self.rescaled) {
            return self.arrive();
        }
        let way = target - self.location;
        let left = way.length();
        self.distance = self.distance.max(left);
        if left <= ARRIVAL {
            self.speed = 0.0;
            return self.arrive();
        }
        let slowest = ARRIVAL * 0.5;
        let fastest = self.distance / SPEED_DIVISOR;
        let mut speed = slowest + (fastest - slowest) * (std::f64::consts::PI * left / self.distance).sin();
        if self.keeping_speed {
            if speed < self.speed {
                speed = self.speed.min(left);
            } else {
                self.keeping_speed = false;
            }
        }
        self.speed = speed;
        self.location += way / left * speed;
    }

    fn is_outside(&self, scene: &Scene, pan: DVec2) -> bool {
        let (w, h) = (f64::from(scene.screen.0), f64::from(scene.screen.1));
        let [left, top, right, bottom] = scene.bounds.map(f64::from);
        let (x, y) = (w / 2.0 + pan.x, h / 2.0 + pan.y);
        right + x < 0.0 || bottom + y < 0.0 || left + x >= w || top + y >= h
    }

    fn frame(&mut self, scene: &Scene, pan: DVec2, following: Following) {
        if self.is_outside(scene, pan) {
            self.reset();
        }
        let same_room = self.settled && self.bounds == scene.bounds && self.scale == scene.geometry.scale();
        if same_room && self.screen == scene.screen && self.followed == Some(scene.target) && self.target.is_none() {
            (self.limited, self.centred) = (PerAxis::default(), PerAxis::default());
            return;
        }
        self.followed = Some(scene.target);
        let Aim { at, limited, centred } = aim(scene);
        let origin = *self.origin.get_or_insert(at);
        let size = |[left, top, right, bottom]: [f32; 4]| (right - left, bottom - top);
        let refit = self.screen != scene.screen || size(self.bounds) != size(scene.bounds);
        if refit || self.leaves_the_middle(scene, pan) {
            self.limited = limited;
            self.head_for(at - origin);
        } else {
            self.limited = PerAxis { x: self.limited.x && limited.x, y: self.limited.y && limited.y };
        }
        self.centred = centred;
        self.rescaled |= self.scale != scene.geometry.scale();
        (self.screen, self.bounds, self.scale, self.settled) = (scene.screen, scene.bounds, scene.geometry.scale(), true);
        if following == Following::On {
            self.advance();
        }
    }

    pub fn follow(&mut self, scene: &Scene, pan: [f32; 2], following: Following, dt_ms: f64) -> [f32; 2] {
        self.clock += dt_ms;
        let frames = ((self.clock / FRAME_MS) as u32).max(u32::from(!self.is_placed()));
        self.clock = (self.clock - f64::from(frames) * FRAME_MS).max(0.0);
        let mut pan = pan;
        for _ in 0..frames.min(MOST_FRAMES) {
            self.frame(scene, DVec2::new(f64::from(pan[0]), f64::from(pan[1])), following);
            pan = self.pan().unwrap_or(pan);
        }
        pan
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (800, 600);
    const FRAME: f64 = FRAME_MS + 0.01;

    fn scene(geometry: &RoomGeometry, size: i32, target: DVec3) -> Scene<'_> {
        let corner = |x: i32, y: i32| geometry.screen_point(DVec3::new(f64::from(x) - 0.5, f64::from(y) - 0.5, 0.0));
        let (top, right, bottom, left) = (corner(0, 0), corner(size, 0), corner(size, size), corner(0, size));
        let bounds = [left.x as f32, top.y as f32 - 100.0, right.x as f32, bottom.y as f32];
        Scene { geometry, tiles: (0, 0, size - 1, size - 1), bounds, screen: SCREEN, target }
    }

    fn settle(camera: &mut Camera, scene: &Scene, pan: [f32; 2], following: Following) -> [f32; 2] {
        (0..400).fold(pan, |pan, _| camera.follow(scene, pan, following, FRAME))
    }

    fn seen_from_the_middle(room: &RoomGeometry, pan: [f32; 2], target: DVec3) -> DVec2 {
        room.screen_point(target) + DVec2::new(f64::from(pan[0]), f64::from(pan[1]))
    }

    #[test]
    fn a_room_that_fits_stays_still() {
        let (room, mut camera) = (RoomGeometry::new(RoomGeometry::ZOOMED_IN), Camera::default());
        let start = settle(&mut camera, &scene(&room, 8, DVec3::new(1.0, 1.0, 0.0)), [0.0; 2], Following::On);
        let end = settle(&mut camera, &scene(&room, 8, DVec3::new(6.0, 1.0, 0.0)), start, Following::On);
        assert_eq!(start, end);
    }

    #[test]
    fn a_large_room_moves_only_when_the_avatar_leaves_the_middle() {
        let (room, mut camera) = (RoomGeometry::new(RoomGeometry::ZOOMED_IN), Camera::default());
        let near = DVec3::new(30.0, 30.0, 0.0);
        let start = settle(&mut camera, &scene(&room, 60, near), [0.0; 2], Following::On);
        let close = settle(&mut camera, &scene(&room, 60, DVec3::new(31.0, 30.0, 0.0)), start, Following::On);
        assert_eq!(start, close);
        let far = DVec3::new(45.0, 20.0, 0.0);
        let first = camera.follow(&scene(&room, 60, far), close, Following::On, FRAME);
        assert_ne!(first, close);
        let end = settle(&mut camera, &scene(&room, 60, far), first, Following::On);
        assert!(seen_from_the_middle(&room, end, far).x.abs() < 300.0, "{end:?}");
    }

    #[test]
    fn switched_off_it_never_moves_and_catches_up_when_switched_on() {
        let (room, mut camera) = (RoomGeometry::new(RoomGeometry::ZOOMED_IN), Camera::default());
        let start = settle(&mut camera, &scene(&room, 60, DVec3::new(30.0, 30.0, 0.0)), [0.0; 2], Following::Off);
        let far = DVec3::new(45.0, 20.0, 0.0);
        let still = settle(&mut camera, &scene(&room, 60, far), start, Following::Off);
        assert_eq!(start, still);
        let moved = settle(&mut camera, &scene(&room, 60, far), still, Following::On);
        assert_ne!(still, moved);
    }

    #[test]
    fn a_dragged_view_stays_until_the_avatar_walks() {
        let (room, mut camera) = (RoomGeometry::new(RoomGeometry::ZOOMED_IN), Camera::default());
        let near = DVec3::new(30.0, 30.0, 0.0);
        settle(&mut camera, &scene(&room, 60, near), [0.0; 2], Following::On);
        let dragged = [500.0, -900.0];
        camera.released(dragged, 1.0);
        let still = settle(&mut camera, &scene(&room, 60, near), dragged, Following::On);
        assert_eq!(still, dragged);
        let walked = DVec3::new(31.0, 30.0, 0.0);
        let back = settle(&mut camera, &scene(&room, 60, walked), still, Following::On);
        assert!(seen_from_the_middle(&room, back, walked).x.abs() < 300.0, "{back:?}");
    }
}
