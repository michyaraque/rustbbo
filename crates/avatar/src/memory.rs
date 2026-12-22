use std::hash::{Hash, Hasher};
use std::mem::size_of;
use std::sync::Arc;

use ahash::{AHashMap, AHasher};

use crate::compose::{AssetSource, Composed, Composer, Cycle, Inputs, Portrait, Request, timeless};
use crate::data::Scale;
use crate::figure::FigureEntry;
use crate::geometry::AvatarSet;
use crate::pose::Pose;

const BUDGET: usize = 4 * 1024 * 1024;
const KNOWN_CYCLES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Subject {
    pub pose: Pose,
    pub scale: Scale,
    pub set: AvatarSet,
}

impl From<Portrait> for Subject {
    fn from(portrait: Portrait) -> Self {
        let pose = Pose { body: portrait.dir, head: portrait.dir, ..Pose::default() };
        let set = if portrait.head_only { AvatarSet::Head } else { AvatarSet::Full };
        Self { pose, scale: portrait.scale, set }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemoryKey(u64);

fn digest(parts: impl Hash) -> u64 {
    let mut hasher = AHasher::default();
    parts.hash(&mut hasher);
    hasher.finish()
}

impl MemoryKey {
    pub fn new<'a>(figure: impl Iterator<Item = &'a FigureEntry>, subject: Subject) -> Self {
        let mut hasher = AHasher::default();
        for entry in figure {
            entry.hash(&mut hasher);
        }
        subject.hash(&mut hasher);
        Self(hasher.finish())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Libraries {
    Ready,
    Incomplete,
    Loading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stamp {
    pub epoch: u64,
    pub arrivals: u64,
}

#[derive(Debug)]
pub struct Memory {
    pub composed: Arc<Composed>,
    pub libraries: Libraries,
    pub images: Vec<u64>,
    stamp: Stamp,
    used: u64,
}

impl Default for Memory {
    fn default() -> Self {
        Self { composed: Arc::default(), libraries: Libraries::Loading, images: Vec::new(), stamp: Stamp::default(), used: 0 }
    }
}

impl Memory {
    fn is_current(&self, stamp: Stamp) -> bool {
        self.stamp.epoch == stamp.epoch && (self.libraries != Libraries::Loading || self.stamp.arrivals == stamp.arrivals)
    }

    fn bytes(&self) -> usize {
        size_of::<(MemoryKey, Self)>() + self.composed.bytes()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Memories {
    known: AHashMap<MemoryKey, Memory>,
    cycles: AHashMap<u64, Option<Cycle>>,
    clock: u64,
    epoch: u64,
    bytes: usize,
}

impl Memories {
    fn recall(&mut self, key: MemoryKey, stamp: Stamp) -> Option<&mut Memory> {
        self.clock += 1;
        let memory = self.known.get_mut(&key).filter(|memory| memory.is_current(stamp))?;
        memory.used = self.clock;
        Some(memory)
    }

    fn keep(&mut self, key: MemoryKey, memory: Memory) {
        if std::mem::replace(&mut self.epoch, memory.stamp.epoch) != memory.stamp.epoch {
            self.retain(|kept, epoch| kept.stamp.epoch == epoch);
        }
        self.bytes += memory.bytes();
        if let Some(replaced) = self.known.insert(key, memory) {
            self.bytes -= replaced.bytes();
        }
        if self.bytes > BUDGET {
            self.forget_older_half(key);
        }
    }

    fn retain(&mut self, wanted: impl Fn(&Memory, u64) -> bool) {
        let (epoch, mut bytes) = (self.epoch, 0);
        self.known.retain(|_, memory| {
            let keep = wanted(memory, epoch);
            bytes += if keep { memory.bytes() } else { 0 };
            keep
        });
        self.bytes = bytes;
    }

    fn forget_older_half(&mut self, newest: MemoryKey) {
        let mut used: Vec<u64> = self.known.values().map(|memory| memory.used).collect();
        let middle = used.len() / 2;
        let (_, &mut median, _) = used.select_nth_unstable(middle);
        let latest = self.known.get(&newest).map(|memory| memory.used);
        self.retain(|memory, _| memory.used > median || Some(memory.used) == latest);
    }
}

impl Composer {
    pub fn recalls(&mut self, key: MemoryKey, stamp: Stamp) -> bool {
        self.memories.recall(key, stamp).is_some()
    }

    pub fn memory(&mut self, key: MemoryKey) -> &mut Memory {
        self.memories.known.entry(key).or_default()
    }

    pub fn remember(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        subject: Subject,
        (key, stamp, libraries): (MemoryKey, Stamp, Libraries),
    ) {
        let Subject { pose, scale, set } = subject;
        let mut composed = Composed::default();
        self.compose_request(inputs, source, Request { figure, pose, scale, set }, &mut composed);
        let used = self.memories.clock;
        self.memories.keep(key, Memory { composed: Arc::new(composed), libraries, images: Vec::new(), stamp, used });
    }

    pub fn compose_in_room(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        (pose, scale): (Pose, Scale),
        out: &mut Composed,
    ) {
        match scale {
            Scale::Large => self.compose_into(inputs, source, figure, pose, scale, out),
            Scale::Small => self.compose_halved_into(inputs, source, figure, pose, out),
        }
    }

    pub fn moment(&mut self, inputs: &Inputs, figure: &[FigureEntry], (pose, scale): (Pose, Scale)) -> MemoryKey {
        let resting = timeless(pose);
        let effects = inputs.effects.len();
        let phase = Cycle::phase(self.known_cycle(inputs, Pose { body: 0, head: 0, ..resting }, effects), &pose);
        MemoryKey(digest((figure, resting, phase, scale, effects)))
    }

    pub fn recall_in_room(&mut self, moment: MemoryKey, epoch: u64) -> Option<Arc<Composed>> {
        self.memories.recall(moment, Stamp { epoch, arrivals: 0 }).map(|memory| memory.composed.clone())
    }

    pub fn remember_in_room(&mut self, moment: MemoryKey, epoch: u64, composed: Arc<Composed>) {
        let (stamp, used) = (Stamp { epoch, arrivals: 0 }, self.memories.clock);
        self.memories.keep(moment, Memory { composed, libraries: Libraries::Ready, images: Vec::new(), stamp, used });
    }

    fn known_cycle(&mut self, inputs: &Inputs, resting: Pose, effects: usize) -> Option<Cycle> {
        let key = digest((resting, effects));
        if let Some(&cycle) = self.memories.cycles.get(&key) {
            return cycle;
        }
        if self.memories.cycles.len() >= KNOWN_CYCLES {
            self.memories.cycles.clear();
        }
        let cycle = self.cycle(inputs, resting);
        self.memories.cycles.insert(key, cycle);
        cycle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::parse_figure;

    fn key(figure: &str) -> MemoryKey {
        let portrait = Portrait { scale: Scale::Large, dir: 2, head_only: true };
        MemoryKey::new(parse_figure(figure).iter(), portrait.into())
    }

    fn memory(stamp: Stamp, libraries: Libraries, used: u64) -> Memory {
        Memory { stamp, libraries, used, ..Memory::default() }
    }

    #[test]
    fn a_memory_lasts_while_its_libraries_do() {
        let mut composer = Composer::default();
        let at = |epoch, arrivals| Stamp { epoch, arrivals };
        composer.memories.keep(key("hd-180-1"), memory(at(1, 5), Libraries::Loading, 0));
        assert!(composer.recalls(key("hd-180-1"), at(1, 5)));
        assert!(!composer.recalls(key("hd-180-1"), at(1, 6)));
        composer.memory(key("hd-180-1")).libraries = Libraries::Ready;
        assert!(composer.recalls(key("hd-180-1"), at(1, 6)));
        assert!(!composer.recalls(key("hd-180-1"), at(2, 6)));
        assert!(!composer.recalls(key("hd-180-2"), at(1, 6)));
    }

    #[test]
    fn a_new_epoch_drops_the_memories_of_the_last_one() {
        let mut memories = Memories::default();
        for (id, epoch) in [(1, 1), (2, 1), (3, 2)] {
            memories.keep(key(&format!("hd-{id}-1")), memory(Stamp { epoch, arrivals: 0 }, Libraries::Ready, id));
        }
        assert_eq!(memories.known.len(), 1);
        assert_eq!(memories.bytes, memories.known.values().map(Memory::bytes).sum::<usize>());
    }

    #[test]
    fn the_least_used_memories_leave_when_the_budget_is_spent() {
        let mut memories = Memories::default();
        let stamp = Stamp { epoch: 1, arrivals: 0 };
        let each = memory(stamp, Libraries::Ready, 0).bytes();
        let count = BUDGET / each + 1;
        for id in 0..count {
            memories.keep(MemoryKey(id as u64), memory(stamp, Libraries::Ready, id as u64));
        }
        assert!(memories.bytes <= BUDGET && memories.known.len() < count);
        assert!(memories.known.contains_key(&MemoryKey(count as u64 - 1)) && !memories.known.contains_key(&MemoryKey(0)));
        assert_eq!(memories.bytes, memories.known.len() * each);
    }
}
