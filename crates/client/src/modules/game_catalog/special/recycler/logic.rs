use proto::messages::{RecyclerFinished, RecyclerMode, RecyclerOutcome, RecyclerStatus};

use crate::session::recycler::RecycledItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Local {
    Off,
    Ready,
    Waiting,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct System {
    mode: RecyclerMode,
    allowed_at: f64,
}

impl System {
    pub fn is_open(self) -> bool {
        self.mode != RecyclerMode::Disabled
    }

    pub fn wait_until(&mut self, at: f64, now: f64) {
        self.allowed_at = at;
        if at > now {
            self.mode = RecyclerMode::Timeout;
        }
    }

    pub fn set(&mut self, status: RecyclerStatus, now: f64) {
        self.mode = status.mode;
        self.wait_until(now + f64::from(status.timeout_seconds), now);
    }

    pub fn wait(self, now: f64) -> i32 {
        if self.mode == RecyclerMode::Timeout { (self.allowed_at - now).ceil().max(0.0) as i32 } else { 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Ignored,
    Done,
    Refused,
}

#[derive(Debug)]
pub struct Logic {
    local: Local,
    slots: Vec<Option<RecycledItem>>,
}

impl Logic {
    pub fn new(slots: usize) -> Self {
        Self { local: Local::Waiting, slots: vec![None; slots] }
    }

    pub fn slots(&self) -> &[Option<RecycledItem>] {
        &self.slots
    }

    pub fn is_ready(&self, system: System) -> bool {
        system.is_open() && self.local == Local::Ready
    }

    pub fn activate(&mut self, system: System) {
        if system.is_open() {
            self.local = Local::Ready;
        }
    }

    pub fn turn_off(&mut self) {
        self.local = Local::Off;
    }

    pub fn is_full(&self) -> bool {
        self.slots.iter().all(Option::is_some)
    }

    pub fn free_slot(&self) -> Option<usize> {
        self.slots.iter().position(Option::is_none)
    }

    pub fn put(&mut self, slot: usize, item: RecycledItem) {
        if let Some(place) = self.slots.get_mut(slot) {
            *place = Some(item);
        }
    }

    pub fn item(&self, slot: usize) -> Option<&RecycledItem> {
        self.slots.get(slot)?.as_ref()
    }

    pub fn clear(&mut self, slot: usize) {
        if let Some(place) = self.slots.get_mut(slot) {
            *place = None;
        }
    }

    pub fn send(&mut self) -> Vec<i32> {
        self.local = Local::Waiting;
        self.slots.iter().flatten().map(|item| item.id).collect()
    }

    pub fn finish(&mut self, finished: RecyclerFinished, system: System) -> Ending {
        if self.local == Local::Off {
            return Ending::Ignored;
        }
        self.local = Local::Ready;
        match finished.outcome {
            _ if !system.is_open() => Ending::Ignored,
            RecyclerOutcome::Failed => Ending::Refused,
            RecyclerOutcome::Done | RecyclerOutcome::Other(_) => Ending::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: i32) -> RecycledItem {
        RecycledItem { id, type_id: 1, wall: false, extra: String::new() }
    }

    #[test]
    fn furni_fill_the_first_free_slot_and_are_sent_together() {
        let mut system = System::default();
        let mut logic = Logic::new(2);
        logic.activate(system);
        assert!(!logic.is_ready(system));
        system.set(RecyclerStatus { mode: RecyclerMode::Enabled, timeout_seconds: 0 }, 10.0);
        logic.activate(system);
        assert!(logic.is_ready(system) && !logic.is_full());
        logic.put(1, item(7));
        assert_eq!(logic.free_slot(), Some(0));
        logic.put(0, item(6));
        assert!(logic.is_full() && logic.free_slot().is_none());
        assert_eq!(logic.send(), [6, 7]);
        assert!(!logic.is_ready(system));
        let finished = RecyclerFinished { outcome: RecyclerOutcome::Failed, prize_id: 0 };
        assert_eq!(logic.finish(finished, system), Ending::Refused);
        logic.turn_off();
        assert_eq!(logic.finish(finished, system), Ending::Ignored);
    }

    #[test]
    fn a_timeout_counts_down_and_opens_a_closed_recycler() {
        let mut system = System::default();
        system.set(RecyclerStatus { mode: RecyclerMode::Disabled, timeout_seconds: 0 }, 5.0);
        assert!(!system.is_open());
        system.set(RecyclerStatus { mode: RecyclerMode::Disabled, timeout_seconds: 4 }, 5.0);
        assert_eq!((system.is_open(), system.wait(5.0), system.wait(8.2), system.wait(20.0)), (true, 4, 1, 0));
    }
}
