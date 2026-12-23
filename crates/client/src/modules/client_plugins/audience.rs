use ahash::AHashSet;
use plugins::events::EventKind;

use super::running::Running;

/// The events some plugin listens to, to know at once that nobody hears one.
#[derive(Debug, Default)]
pub struct Audience(AHashSet<EventKind>);

impl Audience {
    pub fn of(running: &[Running]) -> Self {
        running.iter().filter(|plugin| plugin.is_well()).flat_map(Running::heard).copied().collect()
    }

    pub fn hears(&self, kind: EventKind) -> bool {
        self.0.contains(&kind)
    }
}

impl FromIterator<EventKind> for Audience {
    fn from_iter<T: IntoIterator<Item = EventKind>>(kinds: T) -> Self {
        Self(kinds.into_iter().collect())
    }
}
