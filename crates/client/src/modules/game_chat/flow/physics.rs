use super::entity::attraction;
use super::{Frame, Insert, MAX_ITERATIONS, MOVE_UP_AMOUNT_PIXELS, Stage, VISUALIZATION_OVERLAP_VERTICAL};

const MAX_COLLISION_SIDEWAYS_IMPULSE: f64 = 15.0;
const MOVE_UP_IMPULSE_LIMIT: f64 = 8.0;
const DEFAULT_ATTRACTION_STRENGTH: f64 = 1.0;
const DEFAULT_ATTRACTION_MAX: f64 = 100.0;
const SPACER_WIDTH: f64 = 20.0;

impl<P> Stage<P> {
    pub(super) fn simulate(&mut self) {
        for _ in 0..MAX_ITERATIONS {
            self.pending.clear();
            for r in 0..self.slots.len() {
                self.slots[r].entity.reset_step();
                for a in 0..self.slots.len() {
                    if r != a && self.slots[r].entity.intersects(&self.slots[a].entity) {
                        self.pending.push((r, a));
                    }
                }
            }
            if self.pending.is_empty() {
                break;
            }
            for k in 0..self.pending.len() {
                let (f, s) = self.pending[k];
                self.collide(f, s);
            }
            for slot in &mut self.slots {
                slot.entity.apply_impulses(MOVE_UP_IMPULSE_LIMIT);
            }
        }
    }

    fn collide(&mut self, f: usize, s: usize) {
        let (first, second) = (&self.slots[f].entity, &self.slots[s].entity);
        let fresh = !first.handled.contains(&s) && !second.handled.contains(&f);
        let left = if first.x < second.x { f } else { s };
        let right = if first.x >= second.x { f } else { s };
        let top = if first.y < second.y { f } else { s };
        let bottom = if first.y >= second.y { f } else { s };
        let older = if first.timestamp < second.timestamp { f } else { s };
        let same_y = first.y.trunc() == second.y.trunc();
        let visual_hit = first.visual.intersects(&second.visual);
        let e = |i: usize| &self.slots[i].entity;
        if self.line_by_line {
            if fresh {
                if same_y {
                    let push = -e(older).wide().h;
                    self.slots[older].entity.vertical += push;
                } else {
                    let edge = if visual_hit { e(top).visual.bottom() } else { e(top).wide().bottom() };
                    let push = -(edge - e(bottom).y + 1.0);
                    self.slots[top].entity.vertical += push;
                }
            }
        } else {
            if !fresh {
                return;
            }
            let a = e(left).left_edge();
            let b = e(right).left_edge();
            let o = e(left).edge_width();
            let d = (a + o - b).abs() / 2.0;
            if d <= MAX_COLLISION_SIDEWAYS_IMPULSE {
                self.slots[left].entity.horizontal -= d;
                self.slots[right].entity.horizontal += d + 1.0;
            } else if same_y {
                let push = -e(older).visual.h;
                self.slots[older].entity.vertical += push;
            } else {
                let push = -(e(top).visual.bottom() - e(bottom).y + 1.0);
                self.slots[top].entity.vertical += push;
            }
        }
        self.slots[f].entity.handled.push(s);
        self.slots[s].entity.handled.push(f);
    }

    pub(super) fn scroll_up(&mut self, frame: &Frame) {
        for t in 0..self.slots.len() {
            if self.attraction {
                for r in 0..self.slots.len() {
                    if t != r {
                        let pull =
                            attraction(&self.slots[t].entity, &self.slots[r].entity, DEFAULT_ATTRACTION_STRENGTH, DEFAULT_ATTRACTION_MAX);
                        let entity = &mut self.slots[t].entity;
                        entity.set_x(entity.x + pull);
                    }
                }
            }
            let entity = &mut self.slots[t].entity;
            entity.set_y(entity.y - MOVE_UP_AMOUNT_PIXELS);
        }
        if self.line_by_line {
            let insert = Insert {
                width: SPACER_WIDTH,
                displayed_height: MOVE_UP_AMOUNT_PIXELS + VISUALIZATION_OVERLAP_VERTICAL,
                min_height: Some(MOVE_UP_AMOUNT_PIXELS),
                overlap: [0.0; 4],
                user_screen_x: frame.stage_width / 2.0,
                scrolled_user_x: frame.stage_width / 2.0,
                pan_x: 0.0,
                timestamp: self.time,
                view_bottom: frame.view_bottom,
            };
            self.insert(None, insert, frame.stage_width);
            if let Some(last) = self.slots.last_mut() {
                last.entity.set_full_height_collision(true);
            }
        }
        self.simulate();
    }
}
