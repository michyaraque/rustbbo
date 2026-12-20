use std::cmp::Ordering;
use std::rc::Rc;

use ahash::AHashSet;

use super::animation::{AnimatedScalar, Dynamics};
use super::assets::FxAssets;
use super::logic::{ModelData, ModelEntry};
use super::model::{ConfigData, Context, StatusData};
use super::renderers::Renderer;
use super::visual::VisualConfigs;

const FADE_IN_DURATION_MS: f64 = 150.0;
const FADE_OUT_DURATION_MS: f64 = 350.0;
pub use crate::scene::stacked_additions::STACK_SPACING;

pub struct Visualizer {
    renderer: Renderer,
    assets: Rc<FxAssets>,
    config: Rc<ConfigData>,
    requires_tick: bool,
}

impl Visualizer {
    fn new(assets: Rc<FxAssets>, config: Rc<ConfigData>, status: StatusData, now: f64) -> Result<Self, String> {
        let ctx = Context::new(assets.clone(), config.clone(), status);
        let renderer = Renderer::create(&ctx, now)?;
        Ok(Self { renderer, assets, config, requires_tick: true })
    }

    fn update_data(&mut self, status: StatusData, now: f64) {
        self.requires_tick = true;
        self.renderer.update_data(Context::new(self.assets.clone(), self.config.clone(), status), now);
    }

    fn needs_update(&mut self, now: f64) -> bool {
        let t = self.renderer.needs_update(now);
        self.requires_tick = t || self.renderer.is_continuous();
        t
    }

    fn update(&mut self, now: f64) -> bool {
        let t = self.renderer.update(now);
        self.requires_tick = t || self.renderer.is_continuous() || self.renderer.needs_update(now);
        t
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sprite {
    pub visible: bool,
    pub alpha: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct Addition {
    pub id: u64,
    pub config_id: i32,
    pub variable_id: String,
    visualizer: Option<Visualizer>,
    generation: u32,
    status_update: Option<u32>,
    config_update: Option<u32>,
    part_of_stack: bool,
    showing: bool,
    invisible: bool,
    finished: bool,
    alpha: i32,
    fade_start: f64,
    fade_start_alpha: i32,
    fade_target: i32,
    fade_duration: f64,
    sprite_applied: bool,
}

impl Addition {
    fn new(id: u64, config_id: i32, variable_id: String) -> Self {
        Self {
            id,
            config_id,
            variable_id,
            visualizer: None,
            generation: 0,
            status_update: None,
            config_update: None,
            part_of_stack: false,
            showing: false,
            invisible: false,
            finished: false,
            alpha: 0,
            fade_start: 0.0,
            fade_start_alpha: 0,
            fade_target: 0,
            fade_duration: 0.0,
            sprite_applied: false,
        }
    }

    pub fn frame(&self) -> Option<(&super::bitmap::Bitmap, (u32, u32))> {
        let frame = self.visualizer.as_ref()?.renderer.frame();
        Some((frame.bitmap.as_ref()?, (self.generation, frame.update_id)))
    }

    fn requires_tick(&self) -> bool {
        !self.sprite_applied || self.alpha != self.fade_target || self.visualizer.as_ref().is_some_and(|v| v.requires_tick)
    }

    fn contributes(&self) -> bool {
        self.showing && !self.invisible
    }

    fn show(&mut self, entry: &ModelEntry, configs: &VisualConfigs, assets: &Rc<FxAssets>, now: f64) -> bool {
        let Some(config) = configs.get(self.config_id) else { return self.hide(now) };
        let mut changed = false;
        let config_update = configs.config_update_id(self.config_id);
        let status = StatusData {
            value: entry.value,
            override_range: entry.override_range,
            extra: entry.extra.clone(),
            is_initialize: entry.is_initialize || entry.invisible,
        };
        if self.visualizer.is_none() || self.config_update != Some(config_update) {
            self.dispose_visualizer();
            match Visualizer::new(assets.clone(), config, status, now) {
                Ok(v) => {
                    self.visualizer = Some(v);
                    self.generation = self.generation.wrapping_add(1);
                }
                Err(e) => log::warn!("variable fx {}: {e}", self.config_id),
            }
            self.config_update = Some(config_update);
            self.status_update = Some(entry.update_id);
            changed = true;
        } else if self.status_update != Some(entry.update_id) {
            if let Some(v) = self.visualizer.as_mut() {
                v.update_data(status, now);
            }
            self.status_update = Some(entry.update_id);
            changed = true;
        }
        if self.finished {
            changed = true;
        }
        self.finished = false;
        if entry.invisible {
            return self.start_invisible_fade(now) || changed;
        }
        if self.invisible || !self.showing {
            changed = true;
        }
        self.invisible = false;
        self.showing = true;
        self.start_fade(255, FADE_IN_DURATION_MS, now) || changed
    }

    fn hide(&mut self, now: f64) -> bool {
        let mut changed = self.invisible;
        self.invisible = false;
        if !self.showing && self.fade_target == 0 {
            if self.alpha == 0 {
                changed = changed || !self.finished;
                self.finish_hidden();
            }
            return changed;
        }
        self.showing = false;
        changed = self.start_fade(0, FADE_OUT_DURATION_MS, now) || true;
        if self.alpha == 0 {
            self.finish_hidden();
        }
        changed
    }

    fn start_invisible_fade(&mut self, now: f64) -> bool {
        let changed = !self.invisible || self.showing;
        self.invisible = true;
        self.showing = false;
        self.start_fade(0, FADE_OUT_DURATION_MS, now) || changed
    }

    fn start_fade(&mut self, target: i32, duration: f64, now: f64) -> bool {
        let moved = self.update_fade(now);
        if self.fade_target == target {
            return moved;
        }
        self.fade_start = now;
        self.fade_start_alpha = self.alpha;
        self.fade_target = target;
        self.fade_duration = duration;
        true
    }

    fn update_fade(&mut self, now: f64) -> bool {
        if self.alpha == self.fade_target {
            return false;
        }
        let t = if self.fade_duration <= 0.0 { 1.0 } else { ((now - self.fade_start) / self.fade_duration).clamp(0.0, 1.0) };
        let next = (self.fade_start_alpha as f64 + (self.fade_target - self.fade_start_alpha) as f64 * t + 0.5).floor() as i32;
        if next == self.alpha {
            return false;
        }
        self.alpha = next;
        if self.alpha == 0 && !self.showing && !self.invisible {
            self.finish_hidden();
        }
        true
    }

    fn finish_hidden(&mut self) {
        self.finished = true;
        self.dispose_visualizer();
    }

    fn dispose_visualizer(&mut self) {
        self.visualizer = None;
        self.config_update = None;
        self.status_update = None;
        self.sprite_applied = false;
    }

    fn update_visualizer(&mut self, now: f64) -> bool {
        if self.invisible && !self.showing && self.alpha <= 0 {
            return false;
        }
        let Some(v) = self.visualizer.as_mut() else { return false };
        if v.needs_update(now) { v.update(now) } else { false }
    }

    fn apply(&mut self, sprite: &mut Sprite) {
        self.sprite_applied = true;
        let frame = self.visualizer.as_ref().map(|v| v.renderer.frame()).filter(|f| f.bitmap.is_some());
        let Some(frame) = frame.filter(|_| self.alpha > 0) else {
            sprite.visible = false;
            sprite.alpha = 0;
            return;
        };
        let (w, h) = (frame.width(), frame.height());
        *sprite = Sprite {
            visible: true,
            alpha: self.alpha,
            offset_x: -(w / 2),
            offset_y: if self.part_of_stack { 0 } else { -h },
            width: w,
            height: h,
        };
    }

    fn update(&mut self, sprite: &mut Sprite, now: f64) {
        self.update_fade(now);
        self.update_visualizer(now);
        self.apply(sprite);
    }

    fn animate(&mut self, sprite: &mut Sprite, now: f64) -> bool {
        let mut changed = self.update_fade(now);
        if self.update_visualizer(now) {
            changed = true;
        }
        if !changed && self.sprite_applied {
            return false;
        }
        self.apply(sprite);
        true
    }
}

pub struct Entry {
    pub addition: Addition,
    layer: i32,
    created_at: f64,
    stack_order: i32,
    pub sprite: Sprite,
    y: AnimatedScalar,
    contributes: bool,
    initialized: bool,
    target_y: f64,
}

impl Entry {
    pub fn y(&self) -> i32 {
        (self.y.value() + 0.5).floor() as i32
    }

    fn set_target(&mut self, y: f64, now: f64) -> bool {
        if !self.initialized {
            self.y.snap_to(y, now);
            self.target_y = y;
            self.initialized = true;
            return true;
        }
        if self.target_y == y {
            return false;
        }
        let before = self.y.value();
        self.target_y = y;
        self.y.set_target(y, now);
        self.y.value() != before
    }

    fn needs_tick(&self) -> bool {
        self.initialized && self.y.needs_update(1.0)
    }

    fn freeze(&mut self, now: f64) -> bool {
        let moved = self.y.update(now);
        let value = self.y.value();
        self.y.snap_to(value, now);
        self.target_y = value;
        moved
    }

    fn drawn(&self) -> bool {
        self.sprite.visible && self.sprite.alpha > 0
    }
}

#[derive(Default)]
pub struct Stack {
    entries: Vec<Entry>,
    layout_animating: bool,
    layout_dirty: bool,
    last_had_visible: bool,
    requires_tick: bool,
    sort_needed: bool,
    shown: bool,
    next_target: f64,
}

fn compare(a: &Entry, b: &Entry) -> Ordering {
    a.layer
        .cmp(&b.layer)
        .then(b.stack_order.cmp(&a.stack_order))
        .then(a.created_at.total_cmp(&b.created_at))
        .then(a.addition.config_id.cmp(&b.addition.config_id))
        .then(a.addition.variable_id.cmp(&b.addition.variable_id))
        .then(a.addition.id.cmp(&b.addition.id))
}

impl Stack {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn is_cached_idle(&self) -> bool {
        !self.layout_dirty && !self.layout_animating && !self.requires_tick
    }

    pub fn is_idle_invisible(&self) -> bool {
        !self.last_had_visible && !self.layout_dirty && !self.layout_animating && !self.entries.iter().any(|e| e.addition.contributes())
    }

    pub fn next_target(&self) -> f64 {
        self.next_target
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.drawn())
    }

    fn find(&self, config_id: i32, variable_id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.addition.config_id == config_id && e.addition.variable_id == variable_id)
    }

    fn place(&mut self, index: usize, layer: i32, created_at: f64, stack_order: i32) {
        let e = &mut self.entries[index];
        if e.layer != layer || e.stack_order != stack_order || e.created_at != created_at {
            e.layer = layer;
            e.stack_order = stack_order;
            e.created_at = created_at;
            self.sort_needed = true;
            self.layout_dirty = true;
            self.requires_tick = true;
        }
    }

    fn insert(&mut self, mut addition: Addition, layer: i32, created_at: f64, stack_order: i32) -> usize {
        addition.part_of_stack = true;
        addition.sprite_applied = false;
        self.entries.push(Entry {
            addition,
            layer,
            created_at,
            stack_order,
            sprite: Sprite::default(),
            y: AnimatedScalar::new(Dynamics { acceleration: 0.003, max_speed: 0.35, settle_epsilon: 0.01, deceleration: 0.004 }),
            contributes: true,
            initialized: false,
            target_y: 0.0,
        });
        self.layout_dirty = true;
        self.sort_needed = true;
        self.requires_tick = true;
        self.entries.len() - 1
    }

    pub fn update(&mut self, now: f64) -> bool {
        for e in &mut self.entries {
            e.addition.update(&mut e.sprite, now);
        }
        let changed = self.layout(now, false);
        self.refresh_tick();
        changed
    }

    pub fn animate(&mut self, now: f64) -> bool {
        if self.is_cached_idle() && (!self.last_had_visible || self.shown) {
            return false;
        }
        let mut changed = false;
        for e in &mut self.entries {
            if e.addition.animate(&mut e.sprite, now) {
                changed = true;
            }
        }
        let before = self.entries.len();
        self.entries.retain(|e| !e.addition.finished);
        if self.entries.len() != before {
            changed = true;
            self.layout_dirty = true;
        }
        if !changed && !self.layout_dirty && !self.layout_animating && (!self.last_had_visible || self.shown) {
            self.refresh_tick();
            return false;
        }
        let moved = self.layout(now, true) || changed;
        self.refresh_tick();
        moved
    }

    pub fn hide_composite(&mut self) {
        self.shown = false;
    }

    fn layout(&mut self, now: f64, advance: bool) -> bool {
        if self.sort_needed {
            if self.entries.len() > 1 {
                self.entries.sort_by(compare);
            }
            self.sort_needed = false;
        }
        let mut running = 0.0;
        let mut previous: Option<i32> = None;
        let mut changed = false;
        let mut animating = false;
        let mut any = false;
        for e in &mut self.entries {
            if !e.drawn() {
                continue;
            }
            any = true;
            if e.addition.contributes() {
                e.contributes = true;
                let target = previous.map_or(0.0, |h| running - h as f64 - STACK_SPACING as f64);
                if e.set_target(target, now) {
                    changed = true;
                }
                if advance && e.y.update(now) {
                    changed = true;
                }
                if e.needs_tick() {
                    animating = true;
                }
                running = target;
                previous = Some(e.sprite.height);
            } else if e.contributes {
                e.contributes = false;
                if e.freeze(now) {
                    changed = true;
                }
            }
        }
        self.layout_dirty = false;
        self.next_target = previous.map_or(0.0, |h| running - h as f64 - STACK_SPACING as f64);
        if !any {
            self.layout_animating = false;
            self.last_had_visible = false;
            let was = self.shown;
            self.shown = false;
            return was;
        }
        self.shown = true;
        self.layout_animating = animating;
        self.last_had_visible = true;
        changed
    }

    fn refresh_tick(&mut self) {
        self.requires_tick = self.entries.iter().any(|e| e.addition.requires_tick());
    }
}

#[derive(Default)]
pub struct Controller {
    last_status: Option<u32>,
    last_manager: Option<u32>,
}

impl Controller {
    #[allow(clippy::too_many_arguments)]
    pub fn reconcile(
        &mut self,
        model: Option<&ModelData>,
        configs: &VisualConfigs,
        assets: &Rc<FxAssets>,
        stack: &mut Stack,
        layer: i32,
        next_id: &mut u64,
        now: f64,
    ) -> bool {
        let status_id = model.map(|m| m.update_id);
        let manager_id = Some(configs.update_id());
        if status_id == self.last_status && manager_id == self.last_manager {
            return false;
        }
        let mut changed = false;
        let mut seen: AHashSet<(i32, &str)> = AHashSet::new();
        if let Some(model) = model {
            for (config_id, entries) in &model.by_config {
                let order = configs.get(*config_id).map_or(0, |c| super::visual::stack_order(&c.extra));
                for entry in entries {
                    let index = match stack.find(*config_id, &entry.variable_id) {
                        Some(i) => i,
                        None => {
                            *next_id += 1;
                            changed = true;
                            stack.insert(Addition::new(*next_id, *config_id, entry.variable_id.clone()), layer, entry.created_at, order)
                        }
                    };
                    stack.place(index, layer, entry.created_at, order);
                    if stack.entries[index].addition.show(entry, configs, assets, now) {
                        changed = true;
                    }
                    seen.insert((*config_id, entry.variable_id.as_str()));
                }
            }
        }
        for e in &mut stack.entries {
            if !seen.contains(&(e.addition.config_id, e.addition.variable_id.as_str())) && e.addition.hide(now) {
                changed = true;
            }
        }
        self.last_status = status_id;
        self.last_manager = manager_id;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_round_like_the_reference() {
        let mut a = Addition::new(1, 1, "v".into());
        a.showing = true;
        a.start_fade(255, FADE_IN_DURATION_MS, 0.0);
        a.update_fade(75.0);
        assert_eq!(a.alpha, 128);
        a.update_fade(150.0);
        assert_eq!(a.alpha, 255);
        a.showing = false;
        a.start_fade(0, FADE_OUT_DURATION_MS, 200.0);
        a.update_fade(550.0);
        assert!(a.finished);
    }

    #[test]
    fn stack_orders_by_layer_then_descending_stack_order() {
        let mut s = Stack::default();
        s.insert(Addition::new(1, 5, "a".into()), 0, 10.0, 0);
        s.insert(Addition::new(2, 4, "b".into()), 0, 20.0, 3);
        s.insert(Addition::new(3, 1, "c".into()), 0, 5.0, 0);
        s.layout(0.0, false);
        let ids: Vec<u64> = s.entries.iter().map(|e| e.addition.id).collect();
        assert_eq!(ids, vec![2, 3, 1]);
    }
}
