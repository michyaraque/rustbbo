use ui::layout::Node;

use crate::modules::game_hotel_view::config::parse_int;
use crate::modules::game_hotel_view::count::Countdown;
use crate::modules::game_hotel_view::kit::{Kit, colorize};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request};

const CAPTION: &str = "timer_caption_txt";
const COUNTDOWN: &str = "countdown_widget";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Moment(String),
    CommunityGoal,
}

pub struct Timer {
    node: Node,
    template: Node,
    source: Source,
    remaining: String,
    expired: String,
    countdown: Countdown,
}

pub fn floating_at(params: &[&str], flag: usize) -> Option<(i32, i32)> {
    let position = |index: usize| params.get(index).and_then(|value| parse_int(value)).unwrap_or(0);
    (params.get(flag) == Some(&"true")).then(|| (position(flag + 1), position(flag + 2)))
}

impl Source {
    fn request(&self) -> Request {
        match self {
            Self::Moment(time) => Request::SecondsUntil(time.clone()),
            Self::CommunityGoal => Request::Goal,
        }
    }

    fn seconds(&self, reply: &Reply) -> Option<i32> {
        match (self, reply) {
            (Self::Moment(time), Reply::SecondsUntil(until)) => (until.time == *time).then_some(until.seconds),
            (Self::CommunityGoal, Reply::Goal(goal)) => Some(if goal.expired { 0 } else { goal.seconds_left }),
            _ => None,
        }
    }
}

impl Timer {
    pub fn build(kit: &mut Kit, params: &[&str], source: Source) -> Self {
        let param = |index: usize| params.get(index).copied().unwrap_or_default().to_owned();
        let mut template = kit.layouts().timer.root.clone();
        template.name = kit.actions.widget_name();
        if let Some((x, y)) = floating_at(params, 1) {
            (template.rect.x, template.rect.y) = (x, y);
        }
        colorize(&mut template, &kit.config.common);
        let mut timer =
            Self { node: Node::default(), template, source, remaining: param(4), expired: param(5), countdown: Countdown::default() };
        timer.write(kit);
        timer
    }

    fn caption_key(&self) -> &str {
        match self.countdown.seconds() {
            Some(1..) => &self.remaining,
            Some(_) => &self.expired,
            None => "",
        }
    }

    fn write(&mut self, kit: &mut Kit) {
        let mut node = self.template.clone();
        let key = self.caption_key();
        if let Some(caption) = node.find_mut(CAPTION) {
            caption.visible = !key.is_empty();
            caption.caption = kit.localize(key);
        }
        if let Some(widget) = node.find_mut(COUNTDOWN) {
            widget.visible = self.countdown.seconds().is_none_or(|seconds| seconds > 0);
            self.countdown.write(kit, widget);
        }
        self.node = kit.autosize(node);
    }
}

impl Live for Timer {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(self.source.request());
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        if let Some(seconds) = self.source.seconds(reply) {
            self.countdown.start(seconds, out.now);
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let outdated = self.countdown.is_outdated(kit.now);
        if outdated {
            self.write(kit);
        }
        outdated
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{CommunityGoal, SecondsUntil};

    use super::*;

    const TIME: &str = "2001-01-01 00:00";

    #[test]
    fn floating_timers_take_their_position() {
        assert_eq!(floating_at(&["customtimer", "true", "12", "x"], 1), Some((12, 0)));
        assert_eq!(floating_at(&["customtimer", "false", "12", "5"], 1), None);
    }

    #[test]
    fn only_the_reply_for_its_own_time_starts_the_count() {
        let source = Source::Moment(TIME.into());
        let reply = |time: &str| Reply::SecondsUntil(SecondsUntil { time: time.into(), seconds: 30 });
        assert_eq!((source.seconds(&reply("other")), source.seconds(&reply(TIME))), (None, Some(30)));
        let goal = |expired: bool| Reply::Goal(CommunityGoal { expired, seconds_left: 60, ..CommunityGoal::default() });
        assert_eq!(Source::CommunityGoal.seconds(&goal(false)), Some(60));
        assert_eq!(Source::CommunityGoal.seconds(&goal(true)), Some(0));
        assert_eq!(source.seconds(&goal(false)), None);
    }

    #[test]
    fn the_caption_follows_the_last_reply() {
        let mut timer = Timer {
            node: Node::default(),
            template: Node::default(),
            source: Source::CommunityGoal,
            remaining: "left".into(),
            expired: "over".into(),
            countdown: Countdown::default(),
        };
        assert_eq!(timer.caption_key(), "");
        timer.countdown.start(30, 0.0);
        assert_eq!(timer.caption_key(), "left");
        timer.countdown.start(-5, 0.0);
        assert_eq!(timer.caption_key(), "over");
    }
}
