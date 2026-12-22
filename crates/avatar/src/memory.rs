use std::hash::{Hash, Hasher};

use ahash::AHasher;

use crate::compose::{AssetSource, Composed, Composer, Inputs, Portrait, Request};
use crate::data::Scale;
use crate::figure::FigureEntry;
use crate::geometry::AvatarSet;
use crate::pose::Pose;

const CAPACITY: usize = 128;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryKey(u64);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub epoch: u64,
    pub arrivals: u64,
}

#[derive(Debug)]
pub struct Memory {
    pub composed: Composed,
    pub libraries: Libraries,
    pub images: Vec<u64>,
    key: MemoryKey,
    stamp: Stamp,
    used: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Memories {
    list: Vec<Memory>,
    clock: u64,
}

impl Memory {
    fn is_current(&self, stamp: Stamp) -> bool {
        self.stamp.epoch == stamp.epoch && (self.libraries != Libraries::Loading || self.stamp.arrivals == stamp.arrivals)
    }
}

impl Memories {
    fn slot(&mut self, key: MemoryKey) -> usize {
        if let Some(index) = self.list.iter().position(|memory| memory.key == key) {
            return index;
        }
        if self.list.len() < CAPACITY {
            let stamp = Stamp { epoch: 0, arrivals: 0 };
            self.list.push(Memory {
                composed: Composed::default(),
                libraries: Libraries::Loading,
                images: Vec::new(),
                key,
                stamp,
                used: 0,
            });
            return self.list.len() - 1;
        }
        let oldest = self.list.iter().enumerate().min_by_key(|(_, memory)| memory.used).map_or(0, |(index, _)| index);
        self.list[oldest].key = key;
        oldest
    }
}

impl Composer {
    pub fn recall(&mut self, key: MemoryKey, stamp: Stamp) -> Option<usize> {
        self.memories.clock += 1;
        let clock = self.memories.clock;
        let index = self.memories.list.iter().position(|memory| memory.key == key && memory.is_current(stamp))?;
        self.memories.list[index].used = clock;
        Some(index)
    }

    pub fn memory(&mut self, index: usize) -> &mut Memory {
        &mut self.memories.list[index]
    }

    pub fn remember(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        subject: Subject,
        (key, stamp, libraries): (MemoryKey, Stamp, Libraries),
    ) -> usize {
        let index = self.memories.slot(key);
        let mut composed = std::mem::take(&mut self.memories.list[index].composed);
        let Subject { pose, scale, set } = subject;
        self.compose_request(inputs, source, Request { figure, pose, scale, set }, &mut composed);
        let memory = &mut self.memories.list[index];
        memory.composed = composed;
        memory.images.clear();
        (memory.stamp, memory.libraries, memory.used) = (stamp, libraries, self.memories.clock);
        index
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

    #[test]
    fn a_memory_lasts_while_its_libraries_do() {
        let mut composer = Composer::default();
        let at = |epoch, arrivals| Stamp { epoch, arrivals };
        let index = composer.memories.slot(key("hd-180-1"));
        composer.memories.list[index].stamp = at(1, 5);
        assert_eq!(composer.recall(key("hd-180-1"), at(1, 5)), Some(index));
        assert_eq!(composer.recall(key("hd-180-1"), at(1, 6)), None);
        composer.memories.list[index].libraries = Libraries::Ready;
        assert_eq!(composer.recall(key("hd-180-1"), at(1, 6)), Some(index));
        assert_eq!(composer.recall(key("hd-180-1"), at(2, 6)), None);
        assert_eq!(composer.recall(key("hd-180-2"), at(1, 6)), None);
    }

    #[test]
    fn the_least_used_memory_gives_its_place() {
        let mut memories = Memories::default();
        for id in 0..CAPACITY {
            let index = memories.slot(key(&format!("hd-{id}-1")));
            memories.list[index].used = 10 + id as u64;
        }
        memories.list[7].used = 1;
        assert_eq!(memories.slot(key("hd-9999-1")), 7);
        assert_eq!(memories.list.len(), CAPACITY);
    }
}
