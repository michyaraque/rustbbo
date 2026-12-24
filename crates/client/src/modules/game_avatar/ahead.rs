use std::collections::VecDeque;

use glam::DVec3;
use room::motion::Move;

use super::unit_effect::EFFECT_RIDE;
use super::{POSTURE_DEFAULT, POSTURE_WALK, Unit};

const MOST_STEPS: usize = 2;
const PATIENCE_MS: f64 = 1000.0;
const BACK_MS: i64 = 150;
const NEAR: f64 = 2.5;
const TURN: i32 = 45;
const TURNS: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    to: DVec3,
    since_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ahead {
    told: DVec3,
    is_answered: bool,
    was_walking: bool,
    steps: VecDeque<Step>,
    plan: VecDeque<DVec3>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    Known,
    New,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Trust {
    #[default]
    Full,
    UntilTheHotelMovesIt,
}

fn towards(from: DVec3, to: DVec3) -> i32 {
    let angle = (to.x - from.x).atan2(from.y - to.y).to_degrees();
    ((angle / f64::from(TURN)).round() as i32).rem_euclid(TURNS) * TURN
}

fn tile(at: DVec3) -> (i32, i32) {
    (at.x.round() as i32, at.y.round() as i32)
}

impl Unit {
    fn is_walking(&self) -> bool {
        self.motion.is_moving() && self.posture.as_deref() == Some(POSTURE_WALK)
    }

    fn front(&self) -> DVec3 {
        self.motion.destination().unwrap_or_else(|| self.motion.position())
    }

    fn may_walk_ahead(&self) -> bool {
        let is_standing = self.posture.as_deref().is_none_or(|posture| posture == POSTURE_DEFAULT) && !self.motion.is_moving();
        self.trust == Trust::Full && self.effect.id != EFFECT_RIDE && (is_standing || self.is_walking() || self.ahead.is_some())
    }

    pub fn next_tile(&self) -> (i32, i32) {
        tile(self.front())
    }

    pub fn told_tile(&self) -> (i32, i32) {
        self.ahead.as_ref().map_or_else(|| self.next_tile(), |ahead| tile(ahead.told))
    }

    pub fn is_told_to_walk(&self) -> bool {
        self.ahead.as_ref().map_or_else(|| self.posture.as_deref() == Some(POSTURE_WALK), |ahead| ahead.was_walking)
    }

    pub fn is_ahead(&self) -> bool {
        self.ahead.is_some()
    }

    pub fn plan_ahead(&mut self, way: Vec<DVec3>, now_ms: f64) {
        let tiles = std::iter::once(self.next_tile()).chain(way.iter().map(|place| tile(*place)));
        let is_joined = tiles.clone().zip(tiles.skip(1)).all(|(from, to)| (from.0 - to.0).abs().max((from.1 - to.1).abs()) == 1);
        if way.is_empty() || !is_joined || !self.may_walk_ahead() {
            return;
        }
        let (told, was_walking) = (self.front(), self.is_walking());
        let ahead = self.ahead.get_or_insert_with(|| Ahead {
            told,
            is_answered: false,
            was_walking,
            steps: VecDeque::new(),
            plan: VecDeque::new(),
        });
        ahead.plan = way.into();
        ahead.is_answered = false;
        self.walk_on(now_ms);
    }

    pub(super) fn walk_on(&mut self, now_ms: f64) {
        let Some(ahead) = &mut self.ahead else { return };
        if ahead.steps.front().is_some_and(|step| now_ms - step.since_ms >= PATIENCE_MS) {
            self.trust = Trust::UntilTheHotelMovesIt;
            return self.walk_back(now_ms);
        }
        if self.motion.is_moving() {
            return;
        }
        match ahead.plan.pop_front_if(|_| ahead.steps.len() < MOST_STEPS) {
            Some(to) => {
                ahead.steps.push_back(Step { to, since_ms: now_ms });
                self.step_to(to, now_ms);
            }
            None => self.take_posture(POSTURE_DEFAULT),
        }
    }

    fn take_posture(&mut self, posture: &str) {
        if self.posture.as_deref() != Some(posture) {
            self.posture = Some(posture.into());
        }
        if let Some(pet) = &mut self.pet {
            pet.object.set_direction(self.body, self.head);
            pet.object.set_posture(posture);
        }
    }

    fn step_to(&mut self, to: DVec3, now_ms: f64) {
        let at = self.motion.position();
        let direction = towards(at, to);
        self.motion.move_to(at, Move::to(Some(to)), now_ms as i64);
        (self.body, self.head) = (direction, direction);
        self.take_posture(POSTURE_WALK);
    }

    fn walk_back(&mut self, now_ms: f64) {
        let Some(ahead) = self.ahead.take() else { return };
        self.slide_to(ahead.told, now_ms);
        self.take_posture(POSTURE_DEFAULT);
    }

    fn slide_to(&mut self, to: DVec3, now_ms: f64) {
        let at = self.motion.position();
        let from = if at.distance(to) < NEAR { at } else { to };
        self.motion.move_to(from, Move { animation_time: Some(BACK_MS), ..Move::to(Some(to)) }, now_ms as i64);
    }

    pub(super) fn hear(&mut self, here: DVec3, target: Option<DVec3>, now_ms: f64) -> Heard {
        if target.is_some() {
            self.trust = Trust::Full;
        }
        let Some(ahead) = &mut self.ahead else { return Heard::New };
        let Some(target) = target else {
            let is_from_before = !ahead.is_answered && !(ahead.plan.is_empty() && ahead.steps.is_empty());
            return if is_from_before && tile(here) == tile(ahead.told) { Heard::Known } else { Heard::New };
        };
        if let Some(index) = ahead.steps.iter().position(|step| tile(step.to) == tile(target)) {
            ahead.steps.drain(..=index);
        } else if ahead.steps.is_empty() && ahead.plan.pop_front_if(|next| tile(*next) == tile(target)).is_some() {
            self.step_to(target, now_ms);
        } else {
            return Heard::New;
        }
        if let Some(ahead) = &mut self.ahead {
            (ahead.told, ahead.is_answered, ahead.was_walking) = (target, true, true);
        }
        Heard::Known
    }

    pub(super) fn follow_the_hotel(&mut self, here: DVec3, step: Move, now_ms: f64) {
        let is_ahead = self.ahead.take().is_some();
        let at = self.motion.position();
        match step.target {
            Some(_) if is_ahead && at.distance(here) < NEAR => self.motion.move_to(at, step, now_ms as i64),
            None if is_ahead && at.distance(here) > 0.0 => self.slide_to(here, now_ms),
            _ => self.motion.move_to(here, step, now_ms as i64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::standing_unit;
    use super::*;

    const FRAME: f64 = 20.0;

    fn at(x: f64) -> DVec3 {
        DVec3::new(x, 0.0, 0.0)
    }

    fn pass(unit: &mut Unit, now: &mut f64, ms: f64) {
        let end = *now + ms;
        while *now < end {
            *now += FRAME;
            unit.motion.update(*now as i64);
            unit.walk_on(*now);
        }
    }

    fn walker(steps: i32) -> (Unit, f64) {
        let (mut unit, now) = (standing_unit(), 1000.0);
        unit.motion.update(now as i64);
        unit.plan_ahead((1..=steps).map(|x| at(f64::from(x))).collect(), now);
        (unit, now)
    }

    fn x(unit: &Unit) -> f64 {
        unit.motion.position().x
    }

    #[test]
    fn it_walks_at_once_and_what_the_hotel_confirms_changes_nothing() {
        let (mut unit, mut now) = walker(3);
        assert_eq!((unit.posture.as_deref(), unit.body), (Some(POSTURE_WALK), 90));
        pass(&mut unit, &mut now, 260.0);
        assert!((x(&unit) - 0.52).abs() < 0.05, "{}", x(&unit));
        let before = x(&unit);
        assert_eq!(unit.hear(at(0.0), Some(at(1.0)), now), Heard::Known);
        assert_eq!(x(&unit), before);
        for step in 2..=3 {
            pass(&mut unit, &mut now, 500.0);
            assert_eq!(unit.hear(at(f64::from(step - 1)), Some(at(f64::from(step))), now), Heard::Known);
        }
        pass(&mut unit, &mut now, 500.0);
        assert_eq!((x(&unit), unit.posture.as_deref()), (3.0, Some(POSTURE_DEFAULT)));
        assert_eq!(unit.hear(at(3.0), None, now), Heard::New);
    }

    #[test]
    fn what_was_said_before_the_click_does_not_stop_it() {
        let (mut unit, mut now) = walker(2);
        pass(&mut unit, &mut now, 100.0);
        assert_eq!(unit.hear(at(0.0), None, now), Heard::Known);
        assert_eq!(unit.hear(at(0.0), Some(at(1.0)), now), Heard::Known);
        assert_eq!(unit.hear(at(1.0), None, now), Heard::New, "the hotel stopped it on the way");
    }

    #[test]
    fn another_way_is_taken_from_where_it_is() {
        let (mut unit, mut now) = walker(3);
        pass(&mut unit, &mut now, 200.0);
        let (before, target) = (unit.motion.position(), DVec3::new(0.0, 1.0, 0.0));
        assert_eq!(unit.hear(at(0.0), Some(target), now), Heard::New);
        unit.follow_the_hotel(at(0.0), Move::to(Some(target)), now);
        assert_eq!((unit.motion.position(), unit.motion.destination()), (before, Some(target)));
        assert!(unit.ahead.is_none());
    }

    #[test]
    fn without_an_answer_it_goes_two_steps_at_most_and_comes_back() {
        let (mut unit, mut now) = walker(9);
        pass(&mut unit, &mut now, 980.0);
        assert!(x(&unit) > 1.0 && x(&unit) <= 2.0);
        pass(&mut unit, &mut now, 300.0);
        assert_eq!((x(&unit), unit.posture.as_deref()), (0.0, Some(POSTURE_DEFAULT)));
        unit.plan_ahead(vec![at(1.0)], now);
        assert!(!unit.is_ahead(), "it waits for the hotel to move it");
        unit.hear(at(0.0), Some(at(1.0)), now);
        unit.plan_ahead(vec![at(1.0)], now);
        assert!(unit.is_ahead());
    }

    #[test]
    fn a_way_that_jumps_or_begins_somewhere_else_is_not_walked() {
        for way in [vec![], vec![at(2.0)], vec![at(0.0)], vec![at(1.0), at(3.0)]] {
            let mut unit = standing_unit();
            unit.plan_ahead(way, 1000.0);
            assert!(!unit.is_ahead());
        }
    }

    #[test]
    fn a_new_click_goes_on_from_the_step_it_is_giving() {
        let (mut unit, mut now) = walker(3);
        pass(&mut unit, &mut now, 200.0);
        assert_eq!((unit.next_tile(), unit.told_tile(), unit.is_told_to_walk()), ((1, 0), (0, 0), false));
        let before = x(&unit);
        unit.plan_ahead(vec![DVec3::new(1.0, 1.0, 0.0)], now);
        assert_eq!((x(&unit), unit.motion.destination()), (before, Some(at(1.0))));
        assert_eq!(unit.hear(at(0.0), Some(at(1.0)), now), Heard::Known);
        pass(&mut unit, &mut now, 400.0);
        assert_eq!(unit.motion.destination(), Some(DVec3::new(1.0, 1.0, 0.0)));
    }
}
