mod entity;
mod physics;
mod rect;

use proto::messages::{ChatMode, ScrollSpeed};

use self::entity::{
    Collider, INPUT_GRAVITY_COEFFICIENT, INPUT_GRAVITY_MAX_IMPULSE, INPUT_GRAVITY_USERPOS_MARGIN, WIDERECT_WIDTH, attraction,
};
use super::motion::Motion;

pub use self::entity::Entity;

pub const MOVE_UP_AMOUNT_PIXELS: f64 = 19.0;
const CLEANUP_TIMER_DELAY: f64 = 5000.0;
const MAX_ITERATIONS: usize = 20;
const VISUALIZATION_OVERLAP_VERTICAL: f64 = 10.0;
const OFFSCREEN_BOTTOM: f64 = -10.0;

pub fn scroll_delay(speed: ScrollSpeed) -> f64 {
    match speed {
        ScrollSpeed::Fast => 3000.0,
        ScrollSpeed::Normal => 6000.0,
        ScrollSpeed::Slow => 12000.0,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Insert {
    pub width: f64,
    pub displayed_height: f64,
    pub min_height: Option<f64>,
    pub overlap: [f64; 4],
    pub user_screen_x: f64,
    pub scrolled_user_x: f64,
    pub pan_x: f64,
    pub timestamp: f64,
    pub view_bottom: f64,
}

pub struct Slot<P> {
    entity: Entity,
    pub motion: Motion,
    pub scrolled_user_x: f64,
    pub payload: Option<P>,
}

impl<P> Slot<P> {
    pub fn resize(&mut self, width: f64, overlap: [f64; 4]) {
        self.entity.resize(width, overlap);
        self.motion.width = width;
    }
}

pub struct Stage<P> {
    slots: Vec<Slot<P>>,
    time: f64,
    last_move_up: f64,
    last_cleanup: f64,
    line_by_line: bool,
    attraction: bool,
    scroll_delay: f64,
    last_view_bottom: f64,
    last_pan: f64,
    pending: Vec<(usize, usize)>,
}

impl<P> Default for Stage<P> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            time: 0.0,
            last_move_up: 0.0,
            last_cleanup: 0.0,
            line_by_line: false,
            attraction: true,
            scroll_delay: scroll_delay(ScrollSpeed::Normal),
            last_view_bottom: 0.0,
            last_pan: 0.0,
            pending: Vec::new(),
        }
    }
}

pub struct Frame {
    pub dt_ms: f64,
    pub pan_x: f64,
    pub view_bottom: f64,
    pub stage_width: f64,
}

impl<P> Stage<P> {
    pub fn refresh(&mut self, mode: ChatMode, speed: ScrollSpeed) {
        self.line_by_line = mode == ChatMode::LineByLine;
        self.attraction = !self.line_by_line;
        self.scroll_delay = scroll_delay(speed);
    }

    pub fn slots(&self) -> impl DoubleEndedIterator<Item = &Slot<P>> {
        self.slots.iter()
    }

    pub fn slots_mut(&mut self) -> impl Iterator<Item = &mut Slot<P>> {
        self.slots.iter_mut()
    }

    pub fn clear(&mut self) {
        let (line_by_line, attraction, scroll_delay) = (self.line_by_line, self.attraction, self.scroll_delay);
        let slots = std::mem::take(&mut self.slots);
        *self = Self { line_by_line, attraction, scroll_delay, slots, ..Self::default() };
        self.slots.clear();
    }

    pub fn insert(&mut self, payload: Option<P>, insert: Insert, stage_width: f64) {
        if self.last_view_bottom == 0.0 {
            self.last_view_bottom = insert.view_bottom;
        }
        let collider = if !self.line_by_line && insert.width < WIDERECT_WIDTH {
            Collider::Limited { offset: 0.0 }
        } else if self.line_by_line {
            Collider::Wide
        } else {
            Collider::Visual
        };
        let mut a = Entity::new(&insert, collider);
        let ov = insert.overlap;
        let mut s = (insert.user_screen_x - a.visual.w / 2.0 - insert.pan_x, insert.view_bottom);
        s.1 -= ov[1];
        s.0 -= ov[0];
        a.initialize_position(s.0, s.1);
        if self.attraction && !self.line_by_line {
            for _ in 0..MAX_ITERATIONS / 2 {
                let pull: f64 =
                    self.slots.iter().map(|b| attraction(&a, &b.entity, INPUT_GRAVITY_COEFFICIENT, INPUT_GRAVITY_MAX_IMPULSE)).sum();
                a.set_x(a.x + pull);
            }
            let mut o = a.x;
            let c = insert.user_screen_x - insert.pan_x;
            let wide_w = a.wide().w;
            let visual_w = a.visual.w;
            if a.x > c - INPUT_GRAVITY_USERPOS_MARGIN {
                o = c - INPUT_GRAVITY_USERPOS_MARGIN;
                if let Collider::Limited { offset } = &mut a.collider {
                    *offset = (*offset + (a.x - o)).min(0.0);
                }
            } else if a.x + visual_w < c + INPUT_GRAVITY_USERPOS_MARGIN {
                o = c - visual_w + INPUT_GRAVITY_USERPOS_MARGIN;
                if let Collider::Limited { offset } = &mut a.collider {
                    *offset = (*offset + (a.x - o)).max(-(wide_w - visual_w));
                }
            }
            a.set_x(o);
            s.0 = o;
        }
        s.0 -= ov[0];
        if self.line_by_line {
            self.last_move_up = self.time;
        }
        let spacer = payload.is_none();
        a.spacer = spacer;
        let mut motion = Motion::new(insert.width, !spacer && self.line_by_line);
        motion.stage_width = stage_width;
        motion.set_pan(self.last_pan);
        motion.warp_to(s.0, s.1);
        self.slots.push(Slot { entity: a, motion, scrolled_user_x: insert.scrolled_user_x, payload });
    }

    pub fn update(&mut self, frame: &Frame) {
        if frame.pan_x != self.last_pan && !self.slots.is_empty() {
            for s in &mut self.slots {
                s.motion.set_pan(frame.pan_x);
            }
        }
        self.last_pan = frame.pan_x;
        for s in &mut self.slots {
            s.motion.stage_width = frame.stage_width;
            s.motion.update(frame.dt_ms);
        }
        self.resize(frame.view_bottom);
        self.time += frame.dt_ms;
        for s in self.slots.iter_mut().filter(|s| !s.entity.spacer) {
            s.entity.sync_to_user(s.scrolled_user_x);
        }
        self.simulate();
        if self.last_move_up + self.scroll_delay < self.time {
            self.scroll_up(frame);
            self.last_move_up = self.time;
        }
        for i in 0..self.slots.len() {
            let slot = &mut self.slots[i];
            slot.entity.sync(&mut slot.motion, false);
            if !slot.entity.spacer {
                slot.entity.set_full_height_collision(false);
                if i > 0 && slot.motion.hit_margin {
                    slot.entity.set_full_height_collision(true);
                    self.slots[i - 1].entity.set_full_height_collision(true);
                }
            }
        }
        if self.last_cleanup + CLEANUP_TIMER_DELAY < self.time {
            self.slots.retain(|s| s.entity.visual.bottom() >= OFFSCREEN_BOTTOM);
            self.last_cleanup = self.time;
        }
    }

    pub(super) fn resize(&mut self, view_bottom: f64) {
        if self.last_view_bottom == 0.0 || self.last_view_bottom == view_bottom {
            return;
        }
        let delta = view_bottom - self.last_view_bottom;
        for s in &mut self.slots {
            s.entity.set_y(s.entity.y + delta);
            s.entity.sync(&mut s.motion, true);
        }
        self.last_view_bottom = view_bottom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(x: f64, ts: f64) -> Insert {
        Insert {
            width: 120.0,
            displayed_height: 36.0,
            min_height: None,
            overlap: [0.0; 4],
            user_screen_x: x,
            scrolled_user_x: x,
            pan_x: 0.0,
            timestamp: ts,
            view_bottom: 180.0,
        }
    }

    fn frame(dt_ms: f64) -> Frame {
        Frame { dt_ms, pan_x: 0.0, view_bottom: 180.0, stage_width: 1000.0 }
    }

    fn run(stage: &mut Stage<u32>, ms: f64) {
        let mut t = 0.0;
        while t < ms {
            stage.update(&frame(16.0));
            t += 16.0;
        }
    }

    #[test]
    fn a_new_bubble_starts_at_the_view_bottom() {
        let mut stage = Stage::default();
        stage.insert(Some(1u32), insert(500.0, 0.0), 1000.0);
        let slot = stage.slots().next().unwrap();
        assert_eq!(slot.motion.y, 180.0);
        assert!(!slot.motion.visible);
    }

    #[test]
    fn a_newer_bubble_pushes_the_older_one_up() {
        let mut stage = Stage::default();
        stage.insert(Some(1u32), insert(500.0, 0.0), 1000.0);
        run(&mut stage, 200.0);
        stage.insert(Some(2u32), insert(500.0, 1.0), 1000.0);
        run(&mut stage, 1000.0);
        let ys: Vec<f64> = stage.slots().map(|s| s.motion.y).collect();
        assert!(ys[0] < ys[1], "{ys:?}");
        assert_eq!(ys[1], 180.0);
        assert!(stage.slots().all(|s| s.motion.visible));
    }

    #[test]
    fn bubbles_scroll_up_on_the_timer_and_leave_the_screen() {
        let mut stage = Stage::default();
        stage.refresh(ChatMode::FreeFlow, ScrollSpeed::Fast);
        stage.insert(Some(1u32), insert(500.0, 0.0), 1000.0);
        run(&mut stage, 3200.0);
        assert_eq!(stage.slots().next().unwrap().motion.y, 180.0 - MOVE_UP_AMOUNT_PIXELS);
        run(&mut stage, 60_000.0);
        assert_eq!(stage.slots().count(), 0);
    }

    #[test]
    fn line_by_line_inserts_invisible_spacers() {
        let mut stage = Stage::default();
        stage.refresh(ChatMode::LineByLine, ScrollSpeed::Fast);
        stage.insert(Some(1u32), insert(500.0, 0.0), 1000.0);
        run(&mut stage, 3100.0);
        assert_eq!(stage.slots().filter(|s| s.payload.is_none()).count(), 1);
    }

    #[test]
    fn attraction_pulls_a_new_bubble_towards_its_neighbour() {
        let mut stage = Stage::default();
        stage.insert(Some(1u32), insert(500.0, 0.0), 1000.0);
        let alone = Entity::new(&insert(560.0, 1.0), Collider::Visual);
        let pulled = attraction(&alone, &stage.slots[0].entity, INPUT_GRAVITY_COEFFICIENT, INPUT_GRAVITY_MAX_IMPULSE);
        assert!(pulled <= 0.0);
    }
}
