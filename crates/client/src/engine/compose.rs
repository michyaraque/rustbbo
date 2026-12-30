use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHashSet, AHasher};
use platform::clock::{Duration, Instant};
use render::{AvatarVolume, Blend, Clip, ComposeKind, Composite, DrawList, OuterGlow, Quad, Region, Renderer, TexRect};

use crate::wired::effects::EffectTarget;

pub const PENDING_PAGE: u16 = u16::MAX - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompositeKey(pub EffectTarget);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Effect(CompositeKey),
    Image(ImageKey),
    Look(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageKey(pub u64);

struct Entry {
    signature: u64,
    drawn: u64,
    region: Option<Region>,
    used: bool,
    idle: u16,
    job: Option<usize>,
    stand_in: Option<u64>,
}

impl Entry {
    fn new(signature: u64) -> Self {
        Self { signature, drawn: signature, region: None, used: false, idle: 0, job: None, stand_in: None }
    }

    fn bytes(&self) -> u64 {
        self.region.as_ref().map_or(0, |region| u64::from(region.rect.w) * u64::from(region.rect.h) * 4)
    }
}

struct Worn {
    look: u64,
    used: bool,
}

struct Job {
    key: Slot,
    signature: u64,
    size: (u32, u32),
    kind: ComposeKind,
    quads: std::ops::Range<usize>,
}

const LOOKS_TIME: Duration = Duration::from_millis(4);
const KEPT_FRAMES: u16 = 240;
const KEPT_BYTES: u64 = 32 << 20;
const MOST_BYTES: u64 = 256 << 20;
const OFF_GRID: f32 = 0.01;

#[derive(Default)]
pub struct Compositions {
    entries: AHashMap<Slot, Entry>,
    worn: AHashMap<EffectTarget, Worn>,
    shown: Vec<bool>,
    looks: Vec<usize>,
    turn: usize,
    looks_bytes: u64,
    jobs: Vec<Job>,
    quads: Vec<Quad>,
    resolved: Vec<Option<TexRect>>,
    baked: u64,
    pub avatar_volume: AvatarVolume,
    undressed: Vec<Quad>,
    outfit: Vec<Quad>,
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
        (q.color, q.blend, q.garment).hash(&mut h);
        for v in [q.origin, q.axis_x, q.axis_y, q.repeat, q.offset].iter().flatten() {
            v.to_bits().hash(&mut h);
        }
        q.opacity.to_bits().hash(&mut h);
    }
    h.finish()
}

fn scale_of(q: &Quad) -> Option<f32> {
    let scale = q.axis_x[0] / f32::from(q.tex.w.max(1));
    let is_plain = q.repeat[0].abs() == 1.0 && q.repeat[1] == 1.0 && q.offset == [0.0; 2] && !q.halved && !q.greyscale;
    let is_even = q.axis_x[1] == 0.0 && q.axis_y[0] == 0.0 && (q.axis_y[1] - scale * f32::from(q.tex.h)).abs() < OFF_GRID;
    (scale > 0.0 && is_plain && is_even && q.blend == Blend::Normal).then_some(scale)
}

fn is_same_wearer(a: &Quad, b: &Quad) -> bool {
    let is_worn = a.garment.order > 0 && b.garment.order >= a.garment.order;
    let looks_alike = a.clip == b.clip && a.opacity == b.opacity && a.filter == b.filter;
    is_worn && looks_alike && scale_of(a).is_some_and(|scale| scale_of(b).is_some_and(|other| (scale - other).abs() < 0.001))
}

struct Outfit {
    origin: [f32; 2],
    size: (u32, u32),
    scale: f32,
}

fn lay_out(run: &[Quad], laid: &mut Vec<Quad>) -> Option<Outfit> {
    laid.clear();
    let scale = scale_of(run.first()?)?;
    let edge = |axis: usize| run.iter().map(|q| q.origin[axis]).fold(f32::MAX, f32::min);
    let origin = [edge(0), edge(1)];
    let (mut width, mut height) = (0, 0);
    for q in run {
        let at = [(q.origin[0] - origin[0]) / scale, (q.origin[1] - origin[1]) / scale];
        if at.iter().any(|v| (v - v.round()).abs() > OFF_GRID) {
            return None;
        }
        let at = at.map(f32::round);
        let plain = Quad { origin: at, clip: Clip::None, opacity: 1.0, filter: None, ..*q };
        laid.push(plain.scaled(f32::from(q.tex.w), f32::from(q.tex.h)));
        width = width.max(at[0] as u32 + u32::from(q.tex.w));
        height = height.max(at[1] as u32 + u32::from(q.tex.h));
    }
    Some(Outfit { origin, size: (width, height), scale })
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
        let entry = self.entries.entry(key).or_insert_with(|| Entry::new(signature));
        entry.used = true;
        if entry.signature == signature
            && entry.drawn == signature
            && let Some(region) = &entry.region
        {
            return region.rect;
        }
        entry.signature = signature;
        let job = Job { key, signature, size, kind, quads: self.quads.len()..self.quads.len() + quads.len() };
        let slot = match entry.job {
            Some(i) => {
                self.jobs[i] = job;
                i
            }
            None => {
                self.jobs.push(job);
                *entry.job.insert(self.jobs.len() - 1)
            }
        };
        self.quads.extend_from_slice(quads);
        pending(slot, size)
    }

    pub fn request_look(&mut self, target: EffectTarget, size: (u32, u32), kind: ComposeKind, quads: &[Quad]) -> TexRect {
        let look = signature(size, &kind, quads);
        let before = self.worn.insert(target, Worn { look, used: true }).map(|worn| worn.look).filter(|&before| before != look);
        let stand_in = before.and_then(|before| {
            let entry = self.entries.get(&Slot::Look(before))?;
            if entry.region.is_some() { Some(before) } else { entry.stand_in }
        });
        let entry = self.entries.entry(Slot::Look(look)).or_insert_with(|| Entry::new(look));
        entry.used = true;
        if let Some(region) = &entry.region {
            return region.rect;
        }
        entry.stand_in = entry.stand_in.or(stand_in);
        if let Some(slot) = entry.job {
            return pending(slot, size);
        }
        self.request_signed(Slot::Look(look), look, size, kind, quads)
    }

    pub fn dress(&mut self, quads: &mut Vec<Quad>) {
        if self.avatar_volume == AvatarVolume::Off || !quads.iter().any(|q| q.garment.is_shaped) {
            return;
        }
        let mut undressed = std::mem::take(&mut self.undressed);
        std::mem::swap(quads, &mut undressed);
        for run in undressed.chunk_by(is_same_wearer) {
            match self.dressed(run) {
                Some(quad) => quads.push(quad),
                None => quads.extend_from_slice(run),
            }
        }
        undressed.clear();
        self.undressed = undressed;
    }

    fn dressed(&mut self, run: &[Quad]) -> Option<Quad> {
        let first = run.first().filter(|_| run.iter().any(|q| q.garment.is_shaped))?;
        let mut outfit = std::mem::take(&mut self.outfit);
        let quad = lay_out(run, &mut outfit).map(|Outfit { origin, size, scale }| {
            let key = ImageKey(signature(size, &ComposeKind::Image, &outfit));
            let tex = self.request_image(key, size, ComposeKind::Image, &outfit);
            let quad = Quad::sprite(tex, origin[0], origin[1], false).scaled(size.0 as f32 * scale, size.1 as f32 * scale);
            quad.clip(first.clip).opacity(first.opacity).filter(first.filter)
        });
        self.outfit = outfit;
        quad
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

    pub fn bake(&mut self, renderer: &mut Renderer, list: &mut DrawList) {
        self.bake_within(renderer, list, LOOKS_TIME);
    }

    fn bake_within(&mut self, renderer: &mut Renderer, list: &mut DrawList, time: Duration) {
        self.drop_unused(renderer);
        let mut jobs = std::mem::take(&mut self.jobs);
        self.resolved.clear();
        self.resolved.resize(jobs.len(), None);
        self.shown.clear();
        self.shown.resize(jobs.len(), false);
        for q in list.quads.iter().filter(|q| q.tex.page == PENDING_PAGE) {
            if let Some(shown) = self.shown.get_mut(usize::from(q.tex.x)) {
                *shown = true;
            }
        }
        let mut looks = std::mem::take(&mut self.looks);
        for (slot, job) in jobs.iter().enumerate() {
            match job.key {
                Slot::Look(_) if self.shown[slot] => looks.push(slot),
                Slot::Look(_) => {}
                Slot::Effect(_) | Slot::Image(_) => self.draw(renderer, slot, job),
            }
        }
        if !looks.is_empty() {
            let first = self.turn % looks.len();
            looks.rotate_left(first);
        }
        let start = Instant::now();
        for (done, slot) in looks.drain(..).enumerate() {
            if self.looks_bytes >= MOST_BYTES || (done > 0 && start.elapsed() >= time) {
                self.resolved[slot] = self.stand_in(&jobs[slot].key);
            } else {
                self.draw(renderer, slot, &jobs[slot]);
                self.looks_bytes += self.entries.get(&jobs[slot].key).map_or(0, Entry::bytes);
                self.turn = self.turn.wrapping_add(1);
            }
        }
        self.looks = looks;
        jobs.clear();
        self.jobs = jobs;
        self.quads.clear();
        self.patch(list);
    }

    fn drop_unused(&mut self, renderer: &mut Renderer) {
        self.worn.retain(|_, worn| std::mem::take(&mut worn.used));
        let kept_frames = if self.looks_bytes > KEPT_BYTES { 0 } else { KEPT_FRAMES };
        let stand_ins: AHashSet<u64> = self.entries.values().filter(|e| e.used && e.region.is_none()).filter_map(|e| e.stand_in).collect();
        self.looks_bytes = 0;
        self.entries.retain(|slot, e| {
            e.job = None;
            e.idle = if std::mem::take(&mut e.used) { 0 } else { e.idle.saturating_add(1) };
            let keep = match slot {
                Slot::Look(look) if e.region.is_some() => e.idle <= kept_frames || stand_ins.contains(look),
                _ => e.idle == 0,
            };
            if keep {
                self.looks_bytes += if matches!(slot, Slot::Look(_)) { e.bytes() } else { 0 };
            } else if let Some(region) = e.region.take() {
                renderer.free(region);
            }
            keep
        });
    }

    fn draw(&mut self, renderer: &mut Renderer, slot: usize, job: &Job) {
        let Some(entry) = self.entries.get_mut(&job.key).filter(|e| e.signature == job.signature) else { return };
        let composite = Composite { width: job.size.0, height: job.size.1, quads: &self.quads[job.quads.clone()], kind: job.kind };
        if let Some(old) = std::mem::replace(&mut entry.region, renderer.compose(&composite)) {
            renderer.free(old);
        }
        entry.drawn = job.signature;
        self.baked += 1;
        self.resolved[slot] = entry.region.as_ref().map(|region| region.rect);
    }

    fn stand_in(&self, key: &Slot) -> Option<TexRect> {
        let look = self.entries.get(key)?.stand_in?;
        self.entries.get(&Slot::Look(look))?.region.as_ref().map(|region| region.rect)
    }

    fn patch(&self, list: &mut DrawList) {
        if self.resolved.is_empty() {
            return;
        }
        for q in list.quads.iter_mut().filter(|q| q.tex.page == PENDING_PAGE) {
            let Some(rect) = self.resolved.get(usize::from(q.tex.x)).copied().flatten() else { continue };
            if (rect.w, rect.h) != (q.tex.w, q.tex.h) {
                let (x, y) = (f32::from(rect.w) / f32::from(q.tex.w), f32::from(rect.h) / f32::from(q.tex.h));
                q.axis_x = q.axis_x.map(|v| v * x);
                q.axis_y = q.axis_y.map(|v| v * y);
            }
            q.tex = rect;
        }
    }
}

fn pending(slot: usize, (width, height): (u32, u32)) -> TexRect {
    TexRect { page: PENDING_PAGE, x: u16::try_from(slot).unwrap_or(u16::MAX), y: 0, w: width as u16, h: height as u16 }
}

#[cfg(test)]
mod tests {
    use render::Garment;

    use super::*;

    fn quad(x: f32) -> Quad {
        Quad::sprite(TexRect { page: 0, x: 0, y: 0, w: 4, h: 4 }, x, 0.0, false)
    }

    const KEY: CompositeKey = CompositeKey(EffectTarget::Floor(1));

    #[test]
    fn a_changed_source_queues_one_job_per_key() {
        let mut c = Compositions::default();
        let first = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        assert_eq!(first.page, PENDING_PAGE);
        assert_eq!(c.jobs.len(), 1);
        c.jobs.clear();
        c.quads.clear();
        let entry = c.entries.get_mut(&Slot::Effect(KEY)).unwrap();
        entry.job = None;
        let signature = entry.signature;
        assert_eq!(signature, super::signature((8, 8), &ComposeKind::Image, &[quad(0.0)]));
        let again = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(1.0)]);
        assert_eq!(again.page, PENDING_PAGE);
        assert_ne!(c.entries[&Slot::Effect(KEY)].signature, signature);
        assert_eq!(c.jobs.len(), 1);
        c.request(KEY, (8, 8), ComposeKind::Image, &[quad(2.0)]);
        assert_eq!(c.jobs.len(), 1);
    }

    const GLOW: ComposeKind = ComposeKind::Image;

    fn look(c: &mut Compositions, id: i32, x: f32) -> DrawList {
        let tex = c.request_look(EffectTarget::Floor(id), (8, 8), GLOW, &[quad(x)]);
        let mut list = DrawList::default();
        list.push(Quad::sprite(tex, 0.0, 0.0, false));
        list
    }

    #[test]
    fn equal_looks_are_drawn_once_and_kept_for_a_while() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        let mut list = look(&mut c, 1, 0.0);
        list.quads.extend(look(&mut c, 2, 0.0).quads);
        c.bake(&mut renderer, &mut list);
        assert_eq!((c.baked(), c.len()), (1, 1));
        assert_eq!(list.quads[0].tex, list.quads[1].tex);
        for _ in 0..KEPT_FRAMES {
            c.bake(&mut renderer, &mut DrawList::default());
        }
        assert_eq!(look(&mut c, 3, 0.0).quads[0].tex, list.quads[0].tex, "a look that comes back is not drawn again");
        for _ in 0..=KEPT_FRAMES + 1 {
            c.bake(&mut renderer, &mut DrawList::default());
        }
        assert!(c.is_empty());
    }

    #[test]
    fn a_look_out_of_the_screen_is_not_drawn() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        look(&mut c, 1, 0.0);
        c.bake(&mut renderer, &mut DrawList::default());
        assert_eq!(c.baked(), 0);
        let mut list = look(&mut c, 1, 0.0);
        c.bake(&mut renderer, &mut list);
        assert_eq!(c.baked(), 1);
    }

    #[test]
    fn a_look_without_time_shows_the_last_one_and_all_get_their_turn() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        let looks = |c: &mut Compositions, step: f32| {
            let mut list = DrawList::default();
            (0..3).for_each(|id| list.quads.extend(look(c, id, step + id as f32 * 100.0).quads));
            list
        };
        let mut list = looks(&mut c, 0.0);
        c.bake_within(&mut renderer, &mut list, Duration::MAX);
        let first: Vec<_> = list.quads.iter().map(|q| q.tex).collect();
        let mut changed = [false; 3];
        for step in 1..=3 {
            let mut list = looks(&mut c, step as f32);
            c.bake_within(&mut renderer, &mut list, Duration::ZERO);
            for ((q, first), changed) in list.quads.iter().zip(&first).zip(&mut changed) {
                assert_ne!(q.tex.page, PENDING_PAGE);
                *changed |= q.tex != *first;
            }
        }
        assert_eq!((c.baked(), changed), (6, [true; 3]));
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
        c.bake(&mut renderer, &mut DrawList::default());
        let image = c.request_image(key, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        assert_eq!(c.drawn_image(key), Some(image));
        c.request_image(key, (8, 8), ComposeKind::Image, &[quad(1.0)]);
        assert_eq!(c.drawn_image(key), None);
        assert_eq!(c.request_image(key, (8, 8), ComposeKind::Image, &[quad(1.0)]).page, PENDING_PAGE);
        c.bake(&mut renderer, &mut DrawList::default());
        assert!(c.drawn_image(key).is_some());
    }

    #[test]
    fn a_forgotten_image_is_asked_for_again() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        let key = ImageKey(9);
        c.request_version(key, 1, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer, &mut DrawList::default());
        let image = c.shown(key, 1).expect("the image was drawn");
        c.forget_drawings(&mut renderer);
        assert_eq!((c.shown(key, 1), c.latest(key), c.hold(image)), (None, None, false));
        assert_eq!(c.request_version(key, 1, (8, 8), ComposeKind::Image, &[quad(0.0)]).page, PENDING_PAGE);
        c.bake(&mut renderer, &mut DrawList::default());
        assert!(c.shown(key, 1).is_some());
    }

    #[test]
    fn a_held_image_outlives_the_frames_that_do_not_ask_for_it() {
        let Some(mut renderer) = render::headless() else { return };
        let mut c = Compositions::default();
        c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer, &mut DrawList::default());
        let image = c.request(KEY, (8, 8), ComposeKind::Image, &[quad(0.0)]);
        c.bake(&mut renderer, &mut DrawList::default());
        assert!(c.hold(image));
        c.bake(&mut renderer, &mut DrawList::default());
        assert!(c.hold(image));
        c.bake(&mut renderer, &mut DrawList::default());
        c.bake(&mut renderer, &mut DrawList::default());
        assert!(!c.hold(image));
    }

    fn worn(x: f32, order: u8, is_shaped: bool) -> Quad {
        quad(x).garment(Garment { order, is_shaped })
    }

    fn dressed(volume: AvatarVolume, quads: &[Quad]) -> Vec<Quad> {
        let mut quads = quads.to_vec();
        Compositions { avatar_volume: volume, ..Compositions::default() }.dress(&mut quads);
        quads
    }

    #[test]
    fn only_the_quads_of_a_dressed_avatar_become_one_image() {
        let quads = [quad(0.0), worn(10.0, 1, false), worn(12.0, 2, true), quad(30.0), worn(40.0, 1, false)];
        assert_eq!(dressed(AvatarVolume::Off, &quads).len(), 5);
        let shown = dressed(AvatarVolume::On, &quads);
        let pending: Vec<bool> = shown.iter().map(|q| q.tex.page == PENDING_PAGE).collect();
        assert_eq!(pending, [false, true, false, false]);
        assert_eq!((shown[1].origin, shown[1].axis_x, shown[1].axis_y), ([10.0, 0.0], [6.0, 0.0], [0.0, 4.0]));
    }

    #[test]
    fn a_dressed_avatar_keeps_its_clip_its_opacity_and_its_size() {
        let clip = Clip::Rect { x: 8.0, y: 0.0, w: 20.0, h: 20.0 };
        let looks = |q: Quad| q.scaled(8.0, 8.0).clip(clip).opacity(0.5);
        let shown = dressed(AvatarVolume::On, &[looks(worn(10.0, 1, false)), looks(worn(14.0, 2, true))]);
        assert_eq!(shown.len(), 1);
        assert_eq!((shown[0].tex.w, shown[0].tex.h, shown[0].axis_x), (6, 4, [12.0, 0.0]));
        assert_eq!((shown[0].clip, shown[0].opacity), (clip, 0.5));
    }

    #[test]
    fn two_avatars_in_a_row_are_two_images_and_one_off_the_grid_stays_as_it_is() {
        let pair = [worn(0.0, 1, false), worn(0.0, 2, true), worn(50.0, 1, false), worn(50.0, 2, true)];
        assert_eq!(dressed(AvatarVolume::On, &pair).len(), 2);
        let loose = [worn(0.0, 1, false), worn(0.5, 2, true)];
        assert_eq!(dressed(AvatarVolume::On, &loose).iter().filter(|q| q.tex.page == PENDING_PAGE).count(), 0);
    }
}
