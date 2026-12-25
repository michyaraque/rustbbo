use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHasher};
use render::{ComposeKind, Composite, DrawList, OuterGlow, Quad, Region, Renderer, TexRect};

use crate::wired::effects::EffectTarget;

pub const PENDING_PAGE: u16 = u16::MAX - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    Highlight,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompositeKey {
    pub target: EffectTarget,
    pub purpose: Purpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Effect(CompositeKey),
    Image(ImageKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageKey(pub u64);

struct Entry {
    signature: u64,
    drawn: u64,
    region: Option<Region>,
    used: bool,
}

struct Job {
    key: Slot,
    signature: u64,
    size: (u32, u32),
    kind: ComposeKind,
    quads: std::ops::Range<usize>,
}

#[derive(Default)]
pub struct Compositions {
    entries: AHashMap<Slot, Entry>,
    jobs: Vec<Job>,
    quads: Vec<Quad>,
    resolved: Vec<(u16, TexRect)>,
    baked: u64,
}

fn hash_glow(h: &mut AHasher, g: &OuterGlow) {
    (g.color, g.alpha.to_bits(), g.blur_x.to_bits(), g.blur_y.to_bits(), g.strength.to_bits()).hash(h);
}

fn signature(size: (u32, u32), kind: &ComposeKind, quads: &[Quad]) -> u64 {
    let mut h = AHasher::default();
    size.hash(&mut h);
    match kind {
        ComposeKind::Image => 0u8.hash(&mut h),
        ComposeKind::Half => 2u8.hash(&mut h),
        ComposeKind::Filters(filters) => {
            3u8.hash(&mut h);
            for f in filters.iter().flatten() {
                for v in [f.alpha, f.blur_x, f.blur_y, f.strength] {
                    v.to_bits().hash(&mut h);
                }
                (f.color, f.quality, f.inner, f.knockout).hash(&mut h);
            }
        }
        ComposeKind::Masked { masks } => (4u8, masks).hash(&mut h),
        ComposeKind::Glow { first, second } => {
            1u8.hash(&mut h);
            hash_glow(&mut h, first);
            if let Some(g) = second {
                hash_glow(&mut h, g);
            }
        }
    }
    for q in quads {
        q.tex.hash(&mut h);
        (q.color, q.blend).hash(&mut h);
        for v in [q.origin, q.axis_x, q.axis_y, q.repeat, q.offset].iter().flatten() {
            v.to_bits().hash(&mut h);
        }
        q.opacity.to_bits().hash(&mut h);
    }
    h.finish()
}

impl Compositions {
    pub fn request(&mut self, key: CompositeKey, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        self.request_slot(Slot::Effect(key), size, kind, quads)
    }

    pub fn request_image(&mut self, key: ImageKey, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        self.request_slot(Slot::Image(key), size, kind, quads)
    }

    pub fn shown(&mut self, key: ImageKey, version: u64) -> Option<TexRect> {
        self.entries.get(&Slot::Image(key)).filter(|entry| entry.signature == version)?;
        self.drawn_image(key)
    }

    pub fn latest(&self, key: ImageKey) -> Option<TexRect> {
        self.entries.get(&Slot::Image(key))?.region.as_ref().map(|region| region.rect)
    }

    pub fn drawn_image(&mut self, key: ImageKey) -> Option<TexRect> {
        let entry = self.entries.get_mut(&Slot::Image(key)).filter(|entry| entry.drawn == entry.signature)?;
        let rect = entry.region.as_ref()?.rect;
        entry.used = true;
        Some(rect)
    }

    pub fn request_version(&mut self, key: ImageKey, version: u64, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        self.request_signed(Slot::Image(key), version, size, kind, quads)
    }

    fn request_slot(&mut self, key: Slot, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        self.request_signed(key, signature(size, &kind, quads), size, kind, quads)
    }

    fn request_signed(&mut self, key: Slot, signature: u64, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        let entry = self.entries.entry(key).or_insert(Entry { signature, drawn: signature, region: None, used: false });
        entry.used = true;
        if entry.signature == signature
            && entry.drawn == signature
            && let Some(region) = &entry.region
        {
            return region.rect;
        }
        entry.signature = signature;
        let slot = match self.jobs.iter().position(|j| j.key == key) {
            Some(i) => {
                self.jobs[i] = Job { key, signature, size, kind, quads: self.quads.len()..self.quads.len() + quads.len() };
                i
            }
            None => {
                self.jobs.push(Job { key, signature, size, kind, quads: self.quads.len()..self.quads.len() + quads.len() });
                self.jobs.len() - 1
            }
        };
        self.quads.extend_from_slice(quads);
        TexRect { page: PENDING_PAGE, x: slot as u16, y: 0, w: size.0 as u16, h: size.1 as u16 }
    }

    pub fn baked(&self) -> u64 {
        self.baked
    }

    pub fn resident_bytes(&self) -> u64 {
        self.entries.values().filter_map(|e| e.region.as_ref()).map(|r| r.rect.w as u64 * r.rect.h as u64 * 4).sum()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn hold(&mut self, image: TexRect) -> bool {
        let held = self.entries.values_mut().find(|entry| entry.region.as_ref().is_some_and(|region| region.rect == image));
        held.map(|entry| entry.used = true).is_some()
    }

    pub fn forget_drawings(&mut self, renderer: &mut Renderer) {
        for region in self.entries.values_mut().filter_map(|entry| entry.region.take()) {
            renderer.free(region);
        }
    }

    pub fn bake(&mut self, renderer: &mut Renderer) {
        self.entries.retain(|_, e| {
            let keep = std::mem::take(&mut e.used);
            if !keep && let Some(region) = e.region.take() {
                renderer.free(region);
            }
            keep
        });
        for (slot, job) in self.jobs.drain(..).enumerate() {
            let Some(entry) = self.entries.get_mut(&job.key).filter(|e| e.signature == job.signature) else { continue };
            let composite = Composite { width: job.size.0, height: job.size.1, quads: &self.quads[job.quads], kind: job.kind };
            let old = std::mem::replace(&mut entry.region, renderer.compose(&composite));
            if let Some(old) = old {
                renderer.free(old);
            }
            entry.drawn = job.signature;
            self.baked += 1;
            if let Some(region) = &entry.region {
                self.resolved.push((slot as u16, region.rect));
            }
        }
        self.quads.clear();
    }

    pub fn patch(&mut self, list: &mut DrawList) {
        if self.resolved.is_empty() {
            return;
        }
        for q in list.quads.iter_mut().filter(|q| q.tex.page == PENDING_PAGE) {
            if let Some(&(_, rect)) = self.resolved.iter().find(|(slot, _)| *slot == q.tex.x) {
                q.tex = rect;
            }
        }
        self.resolved.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x: f32) -> Quad {
        Quad::sprite(TexRect { page: 0, x: 0, y: 0, w: 4, h: 4 }, x, 0.0, false)
    }

    const KEY: CompositeKey = CompositeKey { target: EffectTarget::Floor(1), purpose: Purpose::Highlight };

    #[test]
    fn a_changed_source_queues_one_job_per_key() {
        let mut c = Compositions::default();
        let first = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        assert_eq!(first.page, PENDING_PAGE);
        assert_eq!(c.jobs.len(), 1);
        c.jobs.clear();
        c.quads.clear();
        let entry = c.entries.get_mut(&Slot::Effect(KEY)).unwrap();
        let signature = entry.signature;
        assert_eq!(signature, super::signature((8, 8), &ComposeKind::Image, &[quad(0.0)]));
        let again = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(1.0)]);
        assert_eq!(again.page, PENDING_PAGE);
        assert_ne!(c.entries[&Slot::Effect(KEY)].signature, signature);
        assert_eq!(c.jobs.len(), 1);
        c.request(KEY, (8, 8), ComposeKind::Image, &[quad(2.0)]);
        assert_eq!(c.jobs.len(), 1);
    }

    #[test]
    fn versioned_images_are_only_shown_once_baked() {
        let mut c = Compositions::default();
        let key = ImageKey(5);
        assert_eq!(c.shown(key, 1), None);
        assert_eq!(c.request_version(key, 1, (8, 8), ComposeKind::Image, &[quad(0.0)]).page, PENDING_PAGE);
        assert_eq!((c.shown(key, 1), c.shown(key, 2), c.latest(key)), (None, None, None));
        assert_eq!(c.jobs[0].signature, 1);
    }

    #[test]
    fn a_changed_image_waits_for_its_new_pixels() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        let key = ImageKey(7);
        c.request_image(key, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        assert_eq!(c.drawn_image(key), None);
        c.bake(&mut renderer);
        let image = c.request_image(key, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        assert_eq!(c.drawn_image(key), Some(image));
        c.request_image(key, (8, 8), ComposeKind::Image, &[quad(1.0)]);
        assert_eq!(c.drawn_image(key), None);
        assert_eq!(c.request_image(key, (8, 8), ComposeKind::Image, &[quad(1.0)]).page, PENDING_PAGE);
        c.bake(&mut renderer);
        assert!(c.drawn_image(key).is_some());
    }

    #[test]
    fn a_forgotten_image_is_asked_for_again() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        let key = ImageKey(9);
        c.request_version(key, 1, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer);
        let image = c.shown(key, 1).expect("the image was drawn");
        c.forget_drawings(&mut renderer);
        assert_eq!((c.shown(key, 1), c.latest(key), c.hold(image)), (None, None, false));
        assert_eq!(c.request_version(key, 1, (8, 8), ComposeKind::Image, &[quad(0.0)]).page, PENDING_PAGE);
        c.bake(&mut renderer);
        assert!(c.shown(key, 1).is_some());
    }

    #[test]
    fn a_held_image_outlives_the_frames_that_do_not_ask_for_it() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer);
        let image = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer);
        assert!(c.hold(image));
        c.bake(&mut renderer);
        assert!(c.hold(image));
        c.bake(&mut renderer);
        c.bake(&mut renderer);
        assert!(!c.hold(image));
    }
}
