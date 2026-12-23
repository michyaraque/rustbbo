use framework::Mark;

use crate::host::{Ctx, Event};

const MESSAGES: Limit = Limit { each_second: 10.0, most: 30.0 };
const ORDERS: Limit = Limit { each_second: 100.0, most: 300.0 };
/// Windows of the client in the middle of the screen that wait for an answer.
const INTERRUPTIONS: Limit = Limit { each_second: 0.1, most: 3.0 };

/// The bytes one call can send to the hotel.
const LONGEST_MESSAGE: usize = 32 << 10;

struct Limit {
    each_second: f64,
    most: f64,
}

struct Bucket {
    limit: Limit,
    left: f64,
    filled: f64,
    is_dry: bool,
}

impl Bucket {
    fn new(limit: Limit) -> Self {
        Self { left: limit.most, limit, filled: 0.0, is_dry: false }
    }

    fn take(&mut self, now: f64, count: usize) -> bool {
        self.left = (self.left + (now - self.filled).max(0.0) * self.limit.each_second).min(self.limit.most);
        self.filled = now;
        let is_enough = self.left >= count as f64;
        if is_enough {
            self.left -= count as f64;
        }
        is_enough
    }

    fn warns(&mut self, is_enough: bool) -> bool {
        let was_dry = std::mem::replace(&mut self.is_dry, !is_enough);
        !is_enough && !was_dry
    }
}

/// How much a plugin can send to the hotel and ask of the client: plenty for a person, nothing for a flood.
pub struct Allowance {
    messages: Bucket,
    orders: Bucket,
    interruptions: Bucket,
}

/// What became of what a plugin has just asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Allowed,
    Dropped,
}

impl Default for Allowance {
    fn default() -> Self {
        Self { messages: Bucket::new(MESSAGES), orders: Bucket::new(ORDERS), interruptions: Bucket::new(INTERRUPTIONS) }
    }
}

fn stays_in_the_client(event: &Event) -> bool {
    matches!(
        event,
        Event::ClearChat(_)
            | Event::DismissNotification(_)
            | Event::LocalChat(_)
            | Event::MirrorRoom
            | Event::MoveCamera(_)
            | Event::Music(_)
            | Event::Notify(_)
            | Event::RoomEffect(_)
            | Event::Selected(_)
            | Event::Sound(_)
            | Event::ToggleChatHistory
            | Event::ToggleSettings
            | Event::Zoom { .. }
    )
}

fn interrupts(event: &Event) -> bool {
    matches!(event, Event::Alert(_) | Event::ConfirmPurchase { .. })
}

impl Allowance {
    /// The player has just used the plugin: it can answer with a window.
    pub fn welcome(&mut self) {
        self.interruptions.left = self.interruptions.limit.most;
    }

    /// Whether it can put one more window before the player now.
    pub fn may_interrupt(&mut self, now: f64) -> bool {
        self.interruptions.take(now, 1)
    }

    /// Takes back what a plugin has just asked for when it is too much.
    pub fn charge(&mut self, ctx: &mut Ctx, since: Mark, id: &str) -> Charge {
        let events = ctx.bus.events_since(since);
        let local = events.iter().filter(|event| stays_in_the_client(event)).count();
        let interruptions = events.iter().filter(|event| interrupts(event)).count();
        let messages = ctx.bus.messages_since(since) + events.len() - local - interruptions;
        if messages + local + interruptions == 0 {
            return Charge::Allowed;
        }
        if ctx.bus.bytes_since(since) > LONGEST_MESSAGE {
            log::warn!("plugin {id} sends too long a message to the hotel: it is dropped");
            ctx.bus.rewind(since);
            return Charge::Dropped;
        }
        let now = ctx.time();
        for (bucket, count, what) in [
            (&mut self.messages, messages, "sends too much to the hotel"),
            (&mut self.orders, local, "asks too much of the client"),
            (&mut self.interruptions, interruptions, "opens too many windows"),
        ] {
            if count == 0 {
                continue;
            }
            let is_enough = bucket.take(now, count);
            if bucket.warns(is_enough) {
                log::warn!("plugin {id} {what}: the rest is dropped until it calms down");
            }
            if !is_enough {
                ctx.bus.rewind(since);
                return Charge::Dropped;
            }
        }
        Charge::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_never_reaches_the_limit_and_a_flood_stops() {
        let mut bucket = Bucket::new(MESSAGES);
        assert!((0..100).all(|step| bucket.take(f64::from(step) * 0.12, 1)));
        let flood = (0..1_000).filter(|_| bucket.take(12.0, 1)).count();
        assert!(flood <= 30, "{flood}");
        assert!(!bucket.take(12.0, 1) && bucket.take(12.5, 1));
    }

    #[test]
    fn it_only_warns_when_it_begins() {
        let mut bucket = Bucket::new(MESSAGES);
        assert_eq!([true, false, false, true, false].map(|is_enough| bucket.warns(is_enough)), [false, true, false, false, true]);
    }
}
