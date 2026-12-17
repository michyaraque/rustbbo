use ahash::AHashMap;
use proto::messages::{WiredHighlight, WiredTransparency};
use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter};
use room::wired_effect::{EffectState, HighlightFilter, HighlightLook, Look};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectTarget {
    Floor(i32),
    Wall(i32),
    Unit(i32),
}

impl EffectTarget {
    pub fn furni(id: i32) -> Self {
        if id < 0 { Self::Wall(id.wrapping_neg()) } else { Self::Floor(id) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Transparency(WiredTransparency),
    Highlight(WiredHighlight),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Buffered {
    transparency: Option<WiredTransparency>,
    highlight: Option<WiredHighlight>,
}

impl Buffered {
    fn is_empty(&self) -> bool {
        self.transparency.is_none() && self.highlight.is_none()
    }
}

#[derive(Default)]
pub struct WiredEffects {
    live: AHashMap<EffectTarget, EffectState>,
    buffered: AHashMap<EffectTarget, Buffered>,
    animating: Vec<EffectTarget>,
}

fn apply_to(state: &mut EffectState, change: Change, initialize: bool, now: i32) {
    match change {
        Change::Transparency(t) => state.set_transparency(t, initialize, now),
        Change::Highlight(h) => state.set_highlight(h, initialize, now),
    }
}

impl WiredEffects {
    pub fn look(&self, target: EffectTarget) -> Option<Look> {
        if self.live.is_empty() {
            return None;
        }
        self.live.get(&target).map(EffectState::look)
    }

    pub fn apply(&mut self, target: EffectTarget, change: Change, initialize: bool, ready: bool, now: i32) {
        if !ready {
            let slot = self.buffered.entry(target).or_default();
            match change {
                Change::Transparency(t) => slot.transparency = Some(t),
                Change::Highlight(h) => slot.highlight = Some(h),
            }
            return;
        }
        if let Some(slot) = self.buffered.get_mut(&target) {
            match change {
                Change::Transparency(_) => slot.transparency = None,
                Change::Highlight(_) => slot.highlight = None,
            }
            if slot.is_empty() {
                self.buffered.remove(&target);
            }
        }
        let state = self.live.entry(target).or_default();
        apply_to(state, change, initialize, now);
        self.track(target);
    }

    pub fn restore(&mut self, target: EffectTarget, now: i32) {
        let Some(slot) = self.buffered.remove(&target) else { return };
        let state = self.live.entry(target).or_default();
        if let Some(t) = slot.transparency {
            state.set_transparency(t, true, now);
        }
        if let Some(h) = slot.highlight {
            state.set_highlight(h, true, now);
        }
        self.track(target);
    }

    pub fn dispose(&mut self, target: EffectTarget, capture: bool) {
        let live = self.live.remove(&target);
        if !capture {
            self.buffered.remove(&target);
            return;
        }
        if let Some(state) = live {
            let slot = Buffered { transparency: state.transparency_data(), highlight: state.highlight_data() };
            if slot.is_empty() {
                self.buffered.remove(&target);
            } else {
                self.buffered.insert(target, slot);
            }
        }
    }

    pub fn clear(&mut self) {
        self.live.clear();
        self.buffered.clear();
        self.animating.clear();
    }

    pub fn tick(&mut self, now: i32) {
        let live = &mut self.live;
        self.animating.retain(|target| match live.get_mut(target) {
            Some(state) => {
                state.update(now);
                state.is_animating()
            }
            None => false,
        });
    }

    fn track(&mut self, target: EffectTarget) {
        let animating = self.live.get(&target).is_some_and(EffectState::is_animating);
        if animating && !self.animating.contains(&target) {
            self.animating.push(target);
        }
    }
}

pub fn sprite_filter(editor: Option<&Filter>, highlight: &HighlightLook) -> Option<Filter> {
    let wired = match highlight.filter() {
        Some(HighlightFilter::Matrix(m)) if !highlight.kind.uses_composite_silhouette() => Some(ColorMatrix(m.map(|v| v as f32))),
        _ => None,
    };
    match (editor, wired) {
        (editor, None) => editor.copied(),
        (None, Some(m)) => Some(Filter { before: Some(m), glow: None, after: [None; MAX_AFTER] }),
        (Some(e), Some(m)) => {
            let mut combined = *e;
            match combined.after.iter_mut().find(|slot| slot.is_none()) {
                Some(slot) if combined.glow.is_some() || combined.before.is_some() => *slot = Some(m),
                _ => combined.before = Some(m),
            }
            Some(combined)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FADE: Change = Change::Transparency(WiredTransparency { transparency: 100, allow_click_through: true, easing: 1 });

    #[test]
    fn wired_matrices_run_after_the_editor_chain() {
        use room::wired_effect::HighlightType;
        let darken = HighlightLook { kind: HighlightType::Darken, strength: 100, color: 0 };
        let alone = sprite_filter(None, &darken).unwrap();
        assert!(alone.before.is_some() && alone.after[0].is_none());
        let editor = Filter { before: Some(ColorMatrix([1.0; 20])), glow: None, after: [None; MAX_AFTER] };
        let both = sprite_filter(Some(&editor), &darken).unwrap();
        assert_eq!((both.before, both.after[0]), (editor.before, alone.before));
        let outline = HighlightLook { kind: HighlightType::Outline, strength: 100, color: 0 };
        assert_eq!(sprite_filter(Some(&editor), &outline), Some(editor));
    }

    #[test]
    fn negative_furni_ids_are_wall_items() {
        assert_eq!(EffectTarget::furni(-7), EffectTarget::Wall(7));
        assert_eq!(EffectTarget::furni(7), EffectTarget::Floor(7));
    }

    #[test]
    fn effects_wait_for_the_object_and_restore_without_transition() {
        let mut fx = WiredEffects::default();
        let target = EffectTarget::Floor(3);
        fx.apply(target, FADE, false, false, 0);
        assert!(fx.look(target).is_none());
        fx.restore(target, 10);
        assert_eq!(fx.look(target).unwrap().alpha_multiplier, 0.0);
        assert!(fx.animating.is_empty());
    }

    #[test]
    fn live_effects_animate_until_done() {
        let mut fx = WiredEffects::default();
        let target = EffectTarget::Unit(1);
        fx.apply(target, FADE, false, true, 0);
        assert_eq!(fx.animating, vec![target]);
        fx.tick(250);
        assert!((fx.look(target).unwrap().alpha_multiplier - 0.5).abs() < 1e-9);
        fx.tick(500);
        assert!(fx.animating.is_empty());
    }

    #[test]
    fn capture_keeps_targets_for_a_later_restore() {
        let mut fx = WiredEffects::default();
        let target = EffectTarget::Wall(2);
        fx.apply(target, FADE, true, true, 0);
        fx.dispose(target, true);
        assert!(fx.look(target).is_none());
        fx.restore(target, 0);
        assert_eq!(fx.look(target).unwrap().alpha_multiplier, 0.0);
        fx.dispose(target, false);
        fx.restore(target, 0);
        assert!(fx.look(target).is_none());
    }
}
