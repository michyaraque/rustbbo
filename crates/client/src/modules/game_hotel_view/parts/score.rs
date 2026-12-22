use ui::layout::Node;

use super::timer::floating_at;
use crate::modules::game_hotel_view::config::parse_int;
use crate::modules::game_hotel_view::kit::{Kit, caption};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request};

const WIDGET: &str = "running_number_widget";
const FIELD: &str = "number_field";
const DEFAULT_STEP_MS: i32 = 50;
const DEFAULT_POLL_MS: i32 = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Runner {
    shown: f64,
    target: f64,
    pending: f64,
}

impl Runner {
    fn advance(&mut self, elapsed: f64, step: f64) {
        if self.shown >= self.target {
            return;
        }
        self.pending += elapsed;
        if self.pending > step {
            self.shown = self.target.min(self.shown + self.pending / step);
            self.pending -= step;
        }
    }
}

pub struct Score {
    node: Node,
    digits: usize,
    step: f64,
    poll: f64,
    runner: Runner,
    started: bool,
    ask_at: Option<f64>,
    last: Option<f64>,
    written: Option<i64>,
}

impl Score {
    pub fn build(kit: &mut Kit, params: &[&str]) -> Option<Self> {
        let number = |index: usize, default: i32| params.get(index).and_then(|value| parse_int(value)).unwrap_or(default).max(0);
        let mut node = kit.widget("element_community_goal_score")?;
        let counter = kit.view("running_number")?;
        let widget = node.find_mut(WIDGET)?;
        widget.kind = "container".into();
        widget.children = vec![counter];
        if let Some((x, y)) = floating_at(params, 4) {
            (node.rect.x, node.rect.y) = (x, y);
        }
        Some(Self {
            node: kit.autosize(node),
            digits: number(1, 0) as usize,
            step: f64::from(number(2, DEFAULT_STEP_MS).max(1)) / 1000.0,
            poll: f64::from(number(3, DEFAULT_POLL_MS).max(1)) / 1000.0,
            runner: Runner::default(),
            started: false,
            ask_at: None,
            last: None,
            written: None,
        })
    }
}

impl Live for Score {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        self.started = false;
        self.ask_at = Some(out.now + self.poll);
        out.push(Request::Goal);
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::Goal(goal) = reply {
            self.runner.target = f64::from(goal.total_score);
            if !std::mem::replace(&mut self.started, true) {
                self.runner.shown = self.runner.target;
                self.written = None;
            }
        }
    }

    fn prepare(&mut self, kit: &mut Kit, out: &mut Outbox) -> bool {
        if self.ask_at.is_some_and(|at| at <= kit.now) {
            self.ask_at = Some(kit.now + self.poll);
            out.push(Request::Goal);
        }
        let elapsed = self.last.replace(kit.now).map_or(0.0, |last| kit.now - last);
        self.runner.advance(elapsed, self.step);
        let number = self.runner.shown as i64;
        if !self.started || self.written == Some(number) {
            return false;
        }
        self.written = Some(number);
        caption(&mut self.node, FIELD, format!("{number:0>width$}", width = self.digits));
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_runs_one_point_every_step() {
        let mut runner = Runner { shown: 10.0, target: 12.0, pending: 0.0 };
        runner.advance(0.04, 0.05);
        assert_eq!(runner.shown, 10.0);
        runner.advance(0.02, 0.05);
        assert_eq!(runner.shown.floor(), 11.0);
        runner.advance(5.0, 0.05);
        assert_eq!(runner.shown, 12.0);
        runner.target = 4.0;
        runner.advance(1.0, 0.05);
        assert_eq!(runner.shown, 12.0);
    }
}
