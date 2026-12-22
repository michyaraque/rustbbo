use ui::layout::Node;

use super::kit::Kit;
use crate::widgets::countdown;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Count {
    seconds: i32,
    since: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Countdown {
    count: Option<Count>,
    shown: Option<i32>,
}

impl Countdown {
    pub fn start(&mut self, seconds: i32, now: f64) {
        self.count = Some(Count { seconds, since: now });
        self.shown = None;
    }

    pub fn seconds(&self) -> Option<i32> {
        self.count.map(|count| count.seconds)
    }

    pub fn left(&self, now: f64) -> i32 {
        self.count.map_or(0, |count| (count.seconds - (now - count.since) as i32).max(0))
    }

    pub fn is_outdated(&self, now: f64) -> bool {
        self.shown != Some(self.left(now))
    }

    pub fn write(&mut self, kit: &Kit, widget: &mut Node) {
        let left = self.left(kit.now);
        self.shown = Some(left);
        widget.kind = "container".into();
        widget.children = vec![countdown::clock(&kit.layouts().countdown.root, countdown::DIGITS, left, |key| kit.localize(key))];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_outdated_only_when_the_second_changes() {
        let mut countdown = Countdown::default();
        assert_eq!((countdown.seconds(), countdown.left(3.0)), (None, 0));
        countdown.start(30, 0.0);
        assert!(countdown.is_outdated(0.0));
        countdown.shown = Some(30);
        assert!(!countdown.is_outdated(0.9));
        assert!(countdown.is_outdated(1.0));
        assert_eq!((countdown.left(12.5), countdown.left(90.0)), (18, 0));
    }
}
