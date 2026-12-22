use super::super::motion::Motion;
use super::rect::Rect;
use super::{Insert, VISUALIZATION_OVERLAP_VERTICAL};

const X_SMOOTHING: f64 = 0.1;
const COLLISION_RECT_EXTRA_WIDTH: f64 = 2500.0;
pub(super) const WIDERECT_WIDTH: f64 = 240.0;
pub(super) const INPUT_GRAVITY_COEFFICIENT: f64 = 60.0;
pub(super) const INPUT_GRAVITY_USERPOS_MARGIN: f64 = 15.0;
pub(super) const INPUT_GRAVITY_MAX_IMPULSE: f64 = 40.0;
const MAX_ATTRACTION_DISTANCE: f64 = 380.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Collider {
    Visual,
    Wide,
    Limited { offset: f64 },
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) visual: Rect,
    collision: Option<Rect>,
    pub(super) collider: Collider,
    overlap: [f64; 4],
    pub(super) horizontal: f64,
    pub(super) vertical: f64,
    last_scrolled_user_x: f64,
    warp_on_next_sync: bool,
    pub(super) handled: Vec<usize>,
    pub(super) spacer: bool,
    pub(super) timestamp: f64,
}

impl Entity {
    pub(super) fn new(insert: &Insert, collider: Collider) -> Self {
        let ov = insert.overlap;
        let mut visual = Rect { x: 0.0, y: 0.0, w: insert.width - (ov[0] + ov[2]), h: 0.0 };
        visual.h = insert.displayed_height - VISUALIZATION_OVERLAP_VERTICAL - (ov[1] + ov[3]);
        if let Some(min) = insert.min_height {
            visual.h = min;
        }
        let collision = match collider {
            Collider::Visual => None,
            Collider::Wide => Some(Rect {
                x: 0.0,
                y: 0.0,
                w: visual.w + 2.0 * COLLISION_RECT_EXTRA_WIDTH,
                h: insert.min_height.unwrap_or(visual.h / 2.0),
            }),
            Collider::Limited { .. } => Some(Rect { x: 0.0, y: 0.0, w: WIDERECT_WIDTH, h: visual.h / 2.0 }),
        };
        let collider = match collider {
            Collider::Limited { .. } => Collider::Limited { offset: -((WIDERECT_WIDTH - visual.w) / 2.0) },
            other => other,
        };
        Self {
            x: 0.0,
            y: 0.0,
            visual,
            collision,
            collider,
            overlap: ov,
            horizontal: 0.0,
            vertical: 0.0,
            last_scrolled_user_x: insert.scrolled_user_x,
            warp_on_next_sync: false,
            handled: Vec::new(),
            spacer: false,
            timestamp: insert.timestamp,
        }
    }

    pub(super) fn resize(&mut self, width: f64, overlap: [f64; 4]) {
        self.overlap = overlap;
        self.visual.w = width - (overlap[0] + overlap[2]);
        if let (Collider::Wide, Some(c)) = (self.collider, self.collision.as_mut()) {
            c.w = self.visual.w + 2.0 * COLLISION_RECT_EXTRA_WIDTH;
        }
        if let Collider::Limited { offset } = &mut self.collider {
            *offset = -((WIDERECT_WIDTH - self.visual.w) / 2.0);
        }
        self.place_collision();
    }

    fn place_collision(&mut self) {
        let x = match self.collider {
            Collider::Visual => return,
            Collider::Wide => self.visual.x - COLLISION_RECT_EXTRA_WIDTH,
            Collider::Limited { offset } => self.visual.x + offset,
        };
        if let Some(c) = &mut self.collision {
            c.x = x;
            c.y = self.visual.y;
        }
    }

    pub(super) fn set_y(&mut self, y: f64) {
        self.y = y;
        self.visual.y = y;
        if let Some(c) = &mut self.collision {
            c.y = y;
        }
    }

    pub(super) fn set_x(&mut self, x: f64) {
        self.x += (x - self.x) * (1.0 - X_SMOOTHING);
        self.visual.x = self.x;
        self.place_collision();
    }

    pub(super) fn initialize_position(&mut self, x: f64, y: f64) {
        self.x = x + self.overlap[0];
        self.y = y + self.overlap[1];
        self.visual.x = self.x;
        self.visual.y = self.y;
        self.place_collision();
    }

    pub(super) fn wide(&self) -> Rect {
        self.collision.unwrap_or(self.visual)
    }

    fn center_x(&self) -> f64 {
        self.x + self.visual.w / 2.0
    }

    pub(super) fn left_edge(&self) -> f64 {
        match self.collider {
            Collider::Limited { offset } => offset + self.x,
            _ => self.x,
        }
    }

    pub(super) fn edge_width(&self) -> f64 {
        match self.collider {
            Collider::Limited { .. } => self.wide().w,
            _ => self.visual.w,
        }
    }

    pub(super) fn intersects(&self, o: &Entity) -> bool {
        match (&self.collision, &o.collision) {
            (Some(c), _) => self.visual.intersects(&o.visual) || c.intersects(&o.wide()),
            (None, Some(oc)) => self.visual.intersects(&o.visual) || self.visual.intersects(oc),
            (None, None) => self.visual.intersects(&o.visual),
        }
    }

    pub(super) fn reset_step(&mut self) {
        self.horizontal = 0.0;
        self.vertical = 0.0;
        self.handled.clear();
    }

    pub(super) fn apply_impulses(&mut self, limit: f64) {
        self.set_x(self.x + self.horizontal);
        self.set_y(self.y + self.vertical.max(-limit));
    }

    pub(super) fn set_full_height_collision(&mut self, full: bool) {
        let h = self.visual.h;
        if let Some(c) = &mut self.collision {
            c.h = if full { h } else { h / 2.0 };
        }
    }

    pub(super) fn sync_to_user(&mut self, scrolled_user_x: f64) {
        let delta = scrolled_user_x - self.last_scrolled_user_x;
        if delta != 0.0 {
            self.x += delta;
            self.visual.x += delta;
            if let Some(c) = &mut self.collision {
                c.x += delta;
            }
            self.last_scrolled_user_x = scrolled_user_x;
            self.warp_on_next_sync = true;
        }
    }

    pub(super) fn sync(&mut self, motion: &mut Motion, warp: bool) {
        let warp = warp || self.warp_on_next_sync;
        self.warp_on_next_sync = false;
        let x = (self.x - self.overlap[0]).trunc();
        let y = (self.y - self.overlap[1]).trunc();
        if warp {
            motion.warp_to(x, y);
        } else {
            motion.move_to(x, y);
        }
    }
}

pub(super) fn attraction(e: &Entity, t: &Entity, strength: f64, max: f64) -> f64 {
    let distance = (t.center_x() - e.center_x()).abs();
    if distance > MAX_ATTRACTION_DISTANCE || distance < 1.0 {
        return 0.0;
    }
    let sign = if e.center_x() <= t.center_x() { 1.0 } else { -1.0 };
    sign * distance.min(strength / distance).min(max)
}
