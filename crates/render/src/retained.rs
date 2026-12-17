use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::quad::Quad;

const SPARE_BUFFERS: usize = 32;
const SPARE_QUADS: usize = 4096;

#[derive(Default)]
struct SlotHasher(u64);

impl Hasher for SlotHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ b as u64;
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

struct Segment {
    key: u64,
    quads: Vec<Quad>,
    used: bool,
}

#[derive(Default)]
pub struct Retained {
    segments: HashMap<u64, Segment, BuildHasherDefault<SlotHasher>>,
    spare: Vec<Vec<Quad>>,
}

impl Retained {
    pub fn replay(&mut self, slot: u64, key: u64, out: &mut Vec<Quad>) -> bool {
        let Some(segment) = self.segments.get_mut(&slot) else { return false };
        segment.used = true;
        if segment.key != key {
            return false;
        }
        out.extend_from_slice(&segment.quads);
        true
    }

    pub fn store(&mut self, slot: u64, key: u64, quads: &[Quad]) {
        let spare = &mut self.spare;
        let segment = self.segments.entry(slot).or_insert_with(|| Segment { key, quads: spare.pop().unwrap_or_default(), used: true });
        segment.key = key;
        segment.used = true;
        segment.quads.clear();
        segment.quads.extend_from_slice(quads);
    }

    pub fn forget(&mut self, slot: u64) {
        if let Some(segment) = self.segments.remove(&slot) {
            recycle(&mut self.spare, segment.quads);
        }
    }

    pub fn sweep(&mut self) {
        let spare = &mut self.spare;
        self.segments.retain(|_, segment| {
            if std::mem::take(&mut segment.used) {
                return true;
            }
            recycle(spare, std::mem::take(&mut segment.quads));
            false
        });
    }

    pub fn len(&self) -> usize {
        self.segments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

fn recycle(spare: &mut Vec<Vec<Quad>>, mut quads: Vec<Quad>) {
    if spare.len() < SPARE_BUFFERS && quads.capacity() <= SPARE_QUADS {
        quads.clear();
        spare.push(quads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::TexRect;

    fn quad(x: f32) -> Quad {
        Quad::sprite(TexRect::default(), x, 0.0, false)
    }

    #[test]
    fn replays_only_the_same_key() {
        let mut retained = Retained::default();
        let mut out = Vec::new();
        assert!(!retained.replay(1, 7, &mut out));
        retained.store(1, 7, &[quad(1.0), quad(2.0)]);
        assert!(retained.replay(1, 7, &mut out));
        assert_eq!(out.iter().map(|q| q.origin[0]).collect::<Vec<_>>(), [1.0, 2.0]);
        assert!(!retained.replay(1, 8, &mut out));
        assert_eq!(out.len(), 2);
        retained.forget(1);
        assert!(!retained.replay(1, 7, &mut out));
    }

    #[test]
    fn sweep_drops_segments_unused_since_the_last_sweep() {
        let mut retained = Retained::default();
        retained.store(1, 1, &[quad(0.0)]);
        retained.store(2, 1, &[quad(0.0)]);
        retained.sweep();
        assert_eq!(retained.len(), 2);
        assert!(retained.replay(1, 1, &mut Vec::new()));
        retained.sweep();
        assert_eq!(retained.len(), 1);
        retained.sweep();
        assert!(retained.is_empty());
    }
}
