use proto::messages::SecondsUntil;
use ui::layout::Node;

use super::config::parse_int;
use super::kit::{Kit, colorize};
use crate::widgets::countdown;

const CAPTION: &str = "timer_caption_txt";
const COUNTDOWN: &str = "countdown_widget";

#[derive(Debug, Clone, Copy, PartialEq)]
struct Count {
    seconds: i32,
    since: f64,
}

impl Count {
    fn left(self, now: f64) -> i32 {
        (self.seconds - (now - self.since) as i32).max(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub name: Box<str>,
    pub floating: Option<(i32, i32)>,
    time: String,
    remaining: String,
    expired: String,
    count: Option<Count>,
    shown: Option<i32>,
}

impl Timer {
    pub fn new(name: Box<str>, params: &[&str]) -> Self {
        let param = |index: usize| params.get(index).copied().unwrap_or_default();
        let position = |index: usize| parse_int(param(index)).unwrap_or(0);
        Self {
            name,
            floating: (param(1) == "true").then(|| (position(2), position(3))),
            time: param(6).to_string(),
            remaining: param(4).to_string(),
            expired: param(5).to_string(),
            count: None,
            shown: None,
        }
    }

    pub fn time(&self) -> &str {
        &self.time
    }

    pub fn on_seconds_until(&mut self, reply: &SecondsUntil, now: f64) {
        if reply.time == self.time {
            self.count = Some(Count { seconds: reply.seconds, since: now });
            self.shown = None;
        }
    }

    fn left(&self, now: f64) -> i32 {
        self.count.map_or(0, |count| count.left(now))
    }

    fn caption_key(&self) -> &str {
        match self.count {
            Some(count) if count.seconds > 0 => &self.remaining,
            Some(_) => &self.expired,
            None => "",
        }
    }

    pub fn outdated(&self, now: f64) -> bool {
        self.shown != Some(self.left(now))
    }

    pub fn node(&mut self, kit: &mut Kit) -> Node {
        let left = self.left(kit.now);
        self.shown = Some(left);
        let mut node = kit.layouts().timer.root.clone();
        node.name = self.name.clone();
        let key = self.caption_key();
        if let Some(caption) = node.find_mut(CAPTION) {
            caption.visible = !key.is_empty();
            caption.caption = kit.localize(key);
        }
        if let Some(widget) = node.find_mut(COUNTDOWN) {
            widget.kind = "container".into();
            widget.visible = self.count.is_none_or(|count| count.seconds > 0);
            widget.children = vec![countdown::clock(&kit.layouts().countdown.root, countdown::DIGITS, left, |key| kit.localize(key))];
        }
        colorize(&mut node, &kit.config.common);
        kit.autosize(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &str = "2001-01-01 00:00";

    fn timer() -> Timer {
        Timer::new("timer".into(), &["customtimer", "true", "12", "x", "left", "over", TIME])
    }

    fn reply(time: &str, seconds: i32) -> SecondsUntil {
        SecondsUntil { time: time.into(), seconds }
    }

    #[test]
    fn floating_timers_take_their_position() {
        assert_eq!(timer().floating, Some((12, 0)));
        assert_eq!(Timer::new("timer".into(), &["customtimer", "false", "12", "5"]).floating, None);
    }

    #[test]
    fn only_the_reply_for_its_own_time_starts_the_count() {
        let mut timer = timer();
        timer.on_seconds_until(&reply("other", 30), 10.0);
        assert_eq!((timer.left(10.0), timer.caption_key()), (0, ""));
        timer.on_seconds_until(&reply(TIME, 30), 10.0);
        assert_eq!((timer.left(12.5), timer.caption_key()), (28, "left"));
        assert_eq!((timer.left(90.0), timer.caption_key()), (0, "left"));
        timer.on_seconds_until(&reply(TIME, -5), 10.0);
        assert_eq!((timer.left(10.0), timer.caption_key()), (0, "over"));
    }

    #[test]
    fn it_is_outdated_when_the_second_changes() {
        let mut timer = timer();
        timer.on_seconds_until(&reply(TIME, 30), 0.0);
        assert!(timer.outdated(0.0));
        timer.shown = Some(30);
        assert!(!timer.outdated(0.9));
        assert!(timer.outdated(1.0));
    }
}
