use std::cell::RefCell;
use std::rc::Rc;

use ahash::AHashMap;

use super::super::bitmap::{Bitmap, Blend};
use super::super::color::{paint_color, target_paint_color};
use super::super::composer::Composer;
use super::super::ids::Width;
use super::super::model::{Context, Frame};
use super::classic::{Overlays, normal_overlays};
use super::{Prebake, prebake};

const DESCRIPTION: &str = "stacked health points";
const HORIZONTAL_SPACING: i32 = 1;
const VERTICAL_SPACING: i32 = 3;
const MAX_ROWS: i32 = 20;
const VALUE_EPSILON: f64 = 1e-4;
const SINGLE_HEART_ANIMATION_MS: f64 = 200.0;
const MIN_HEART_FADE_DURATION_MS: f64 = 100.0;
const MAX_ANIMATION_DURATION_MS: f64 = 1400.0;

struct Assets {
    background: Rc<Bitmap>,
    metallic: Option<Rc<Bitmap>>,
    overlays: Overlays,
}

pub struct StackedPrebake {
    assets: Assets,
    width: i32,
    height: i32,
    hearts: RefCell<AHashMap<u32, Rc<Bitmap>>>,
}

impl StackedPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let metallic = paint_color(ctx.config.color, &ctx.config.extra).metallic;
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let darkening = layer(if metallic {
            "variablefx_stacked_health_points_darkening_metallic"
        } else {
            "variablefx_stacked_health_points_darkening"
        })?;
        let lighting = layer(if metallic {
            "variablefx_stacked_health_points_lighting_metallic"
        } else {
            "variablefx_stacked_health_points_lighting"
        })?;
        let assets = Assets {
            background: layer("variablefx_stacked_health_points_background")?,
            metallic: if metallic { Some(layer("variablefx_stacked_health_points_metallic")?) } else { None },
            overlays: normal_overlays(&darkening, &lighting),
        };
        Ok(Self { width: assets.background.width, height: assets.background.height, assets, hearts: RefCell::new(AHashMap::new()) })
    }

    fn heart(&self, argb: u32) -> Rc<Bitmap> {
        self.hearts
            .borrow_mut()
            .entry(argb)
            .or_insert_with(|| {
                let mut out = Bitmap::new(self.width, self.height);
                let mut c = Composer::new(&mut out);
                c.clear();
                c.draw_tinted_layer(&self.assets.background, 0, 0, argb, Blend::Normal, 255, None);
                if let Some(m) = &self.assets.metallic {
                    c.draw_layer(m, 0, 0, Blend::Add, 255, None);
                }
                for (blend, layer) in &self.assets.overlays {
                    c.draw_layer(layer, 0, 0, *blend, 255, None);
                }
                Rc::new(out)
            })
            .clone()
    }
}

#[derive(Debug, Clone, Default)]
pub struct HeartCountAnimator {
    changed: Vec<usize>,
    duration_ms: f64,
    fade_ms: f64,
    opacities: Vec<f64>,
    stagger_ms: f64,
    start: Vec<f64>,
    start_ms: f64,
    target: usize,
    targets: Vec<f64>,
}

impl HeartCountAnimator {
    pub fn visible_count(&self) -> usize {
        self.opacities.iter().rposition(|&o| o > VALUE_EPSILON).map_or(0, |i| i + 1)
    }

    pub fn opacity(&self, index: usize) -> f64 {
        self.opacities.get(index).copied().unwrap_or(0.0)
    }

    pub fn snap_to(&mut self, target: usize, now: f64) {
        self.duration_ms = 0.0;
        self.fade_ms = 0.0;
        self.stagger_ms = 0.0;
        self.start_ms = now;
        self.target = target;
        self.opacities = vec![1.0; target];
        self.start = self.opacities.clone();
        self.targets = self.opacities.clone();
        self.changed.clear();
    }

    pub fn set_target(&mut self, target: usize, now: f64) {
        self.update(now);
        let n = self.opacities.len().max(target);
        let growing = target as f64 >= self.opacities.iter().take(n).sum::<f64>();
        let mut total = 0.0;
        self.start_ms = now;
        self.target = target;
        self.start = vec![0.0; n];
        self.targets = vec![0.0; n];
        self.changed.clear();
        for i in 0..n {
            let current = self.opacity(i);
            let goal = if i < target { 1.0 } else { 0.0 };
            let delta = (goal - current).abs();
            self.start[i] = current;
            self.targets[i] = goal;
            total += delta;
            if delta > VALUE_EPSILON {
                self.changed.push(i);
            }
        }
        if growing {
            self.changed.sort_unstable();
        } else {
            self.changed.sort_unstable_by(|a, b| b.cmp(a));
        }
        self.duration_ms = if total <= VALUE_EPSILON {
            0.0
        } else {
            let base = (MAX_ANIMATION_DURATION_MS - SINGLE_HEART_ANIMATION_MS) / MAX_ANIMATION_DURATION_MS;
            MAX_ANIMATION_DURATION_MS * (1.0 - base.powf(total))
        };
        if self.duration_ms <= 0.0 || self.changed.is_empty() {
            self.settle();
            return;
        }
        self.fade_ms = self.duration_ms.min(MIN_HEART_FADE_DURATION_MS.max((self.duration_ms / total * 1.5).round()));
        self.stagger_ms = if self.changed.len() > 1 { (self.duration_ms - self.fade_ms) / (self.changed.len() - 1) as f64 } else { 0.0 };
    }

    pub fn needs_update(&self) -> bool {
        !self.changed.is_empty()
    }

    pub fn update(&mut self, now: f64) -> bool {
        if self.duration_ms <= 0.0 || self.changed.is_empty() {
            return false;
        }
        let elapsed = (now - self.start_ms).max(0.0);
        if elapsed >= self.duration_ms {
            return self.settle();
        }
        let mut changed = false;
        for i in 0..self.targets.len() {
            let next = match self.changed.iter().position(|&c| c == i) {
                None => self.targets[i],
                Some(order) => {
                    let t = ((elapsed - order as f64 * self.stagger_ms) / self.fade_ms).clamp(0.0, 1.0);
                    self.start[i] + (self.targets[i] - self.start[i]) * t
                }
            };
            if self.opacities.len() <= i {
                self.opacities.resize(i + 1, 0.0);
            }
            if next != self.opacities[i] {
                self.opacities[i] = next;
                changed = true;
            }
        }
        while self.opacities.len() > self.target && self.opacities.last().is_some_and(|&o| o <= VALUE_EPSILON) {
            self.opacities.pop();
        }
        changed
    }

    fn settle(&mut self) -> bool {
        let filled = vec![1.0; self.target];
        let equal = self.opacities.len() == filled.len() && self.opacities.iter().all(|&o| (o - 1.0).abs() <= VALUE_EPSILON);
        let changed = self.duration_ms != 0.0 || !equal;
        self.opacities = filled;
        self.start = self.opacities.clone();
        self.targets = self.opacities.clone();
        self.changed.clear();
        self.duration_ms = 0.0;
        self.fade_ms = 0.0;
        self.stagger_ms = 0.0;
        changed
    }
}

pub struct Stacked {
    ctx: Context,
    prebake: Rc<StackedPrebake>,
    fill_argb: u32,
    frame: Frame,
    animator: HeartCountAnimator,
    initialized: bool,
    rendered: Vec<i32>,
    rendered_size: (i32, i32, u32),
    target: usize,
}

fn per_row(width: Width) -> i32 {
    if width == Width::Large { 5 } else { 3 }
}

fn fill_argb(ctx: &Context) -> u32 {
    0xFF00_0000 | target_paint_color(ctx.config.color, &ctx.config.extra, ctx.progress, &ctx.status.extra).rgb
}

impl Stacked {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Stacked(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Stacked(Rc::new(StackedPrebake::create(ctx)?))),
        )?;
        Ok(Self {
            fill_argb: fill_argb(ctx),
            ctx: ctx.clone(),
            prebake,
            frame: Frame::default(),
            animator: HeartCountAnimator::default(),
            initialized: false,
            rendered: Vec::new(),
            rendered_size: (-1, -1, 0),
            target: 0,
        })
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn is_continuous(&self) -> bool {
        false
    }

    fn per_row(&self) -> i32 {
        per_row(self.ctx.config.width)
    }

    fn rows(&self) -> i32 {
        let count = self.target.max(self.animator.visible_count()) as i32;
        1.max((count + self.per_row() - 1) / self.per_row())
    }

    fn columns(&self) -> i32 {
        let visible = self.animator.visible_count() as i32;
        if (visible + self.per_row() - 1) / self.per_row() > 1 { self.per_row() } else { visible.min(self.per_row()).max(1) }
    }

    fn size(&self) -> (i32, i32) {
        let (c, r) = (self.columns(), self.rows());
        (c * self.prebake.width + (c - 1) * HORIZONTAL_SPACING, r * self.prebake.height + (r - 1) * VERTICAL_SPACING)
    }

    fn opacity(&self, index: usize) -> i32 {
        ((self.animator.opacity(index) + 1e-9) * 255.0).round().clamp(0.0, 255.0) as i32
    }

    fn opacities(&self) -> impl Iterator<Item = i32> + '_ {
        (0..self.animator.visible_count()).map(|i| self.opacity(i))
    }

    fn signature_matches(&self) -> bool {
        let (w, h) = self.size();
        self.rendered_size == (w, h, self.fill_argb) && self.opacities().eq(self.rendered.iter().copied())
    }

    fn target_count(&self) -> usize {
        let value = self.ctx.status.value - self.ctx.min;
        let range = self.ctx.max - self.ctx.min;
        if !value.is_finite() || !range.is_finite() {
            return 0;
        }
        let cap = self.per_row() * MAX_ROWS;
        (super::super::color::js_int(value).max(0)).min(super::super::color::js_int(range).max(0)).min(cap) as usize
    }

    pub fn update_data(&mut self, ctx: Context, now: f64) {
        self.ctx = ctx;
        self.fill_argb = fill_argb(&self.ctx);
        self.target = self.target_count();
        if !self.initialized || self.ctx.status.is_initialize {
            self.animator.snap_to(self.target, now);
            self.initialized = true;
            return;
        }
        self.animator.set_target(self.target, now);
    }

    pub fn needs_update(&self, _now: f64) -> bool {
        let (w, h) = self.size();
        self.frame.bitmap.is_none()
            || self.frame.width() != w
            || self.frame.height() != h
            || !self.signature_matches()
            || self.animator.needs_update()
    }

    pub fn update(&mut self, now: f64) -> bool {
        if !self.animator.update(now) && !self.needs_update(now) {
            return false;
        }
        let (w, h) = self.size();
        if self.frame.ensure(w, h) {
            self.rendered.clear();
            self.rendered_size = (-1, -1, 0);
        }
        let heart = self.prebake.heart(self.fill_argb);
        let rows = self.rows();
        let per_row = self.per_row();
        let opacities: Vec<i32> = self.opacities().collect();
        let (hw, hh) = (self.prebake.width, self.prebake.height);
        if let Some(bitmap) = self.frame.bitmap.as_mut() {
            let mut c = Composer::new(bitmap);
            c.clear();
            for (i, &alpha) in opacities.iter().enumerate() {
                if alpha <= 0 {
                    continue;
                }
                let (row, column) = (i as i32 / per_row, i as i32 % per_row);
                c.draw_layer(
                    &heart,
                    column * (hw + HORIZONTAL_SPACING),
                    (rows - row - 1) * (hh + VERTICAL_SPACING),
                    Blend::Normal,
                    alpha,
                    None,
                );
            }
        }
        self.rendered = opacities;
        self.rendered_size = (w, h, self.fill_argb);
        self.frame.update_id = self.frame.update_id.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_fade_in_one_after_another() {
        let mut a = HeartCountAnimator::default();
        a.snap_to(2, 0.0);
        a.set_target(4, 0.0);
        assert!(a.needs_update());
        a.update(100.0);
        assert!(a.opacity(2) > 0.0 && a.opacity(3) < a.opacity(2));
        a.update(5000.0);
        assert_eq!((a.visible_count(), a.needs_update()), (4, false));
    }

    #[test]
    fn losing_hearts_trims_the_trailing_invisible_ones() {
        let mut a = HeartCountAnimator::default();
        a.snap_to(3, 0.0);
        a.set_target(1, 0.0);
        a.update(5000.0);
        assert_eq!(a.visible_count(), 1);
    }
}
