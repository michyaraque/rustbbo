use proto::messages::{WiredHighlight, WiredTransparency};

pub const TRANSITION_DURATION_MS: i32 = 500;
pub const PULSE_PERIOD_MS: i32 = 1000;
pub const STRENGTH_STEP: i32 = 5;
const WHITE: i32 = 0xFFFFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HighlightType {
    #[default]
    Outline,
    SoftGlow,
    Darken,
    ColorTint,
    Brighten,
    GlowWithOutline,
    Other(i32),
}

impl HighlightType {
    pub fn of(v: i32) -> Self {
        match v {
            0 => Self::Outline,
            1 => Self::SoftGlow,
            2 => Self::Darken,
            3 => Self::ColorTint,
            4 => Self::Brighten,
            5 => Self::GlowWithOutline,
            other => Self::Other(other),
        }
    }

    pub fn uses_composite_silhouette(self) -> bool {
        matches!(self, Self::Outline | Self::SoftGlow | Self::GlowWithOutline)
    }
}

const STEADY: i32 = 0;
const PULSE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Easing {
    Instant,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

const INSTANT: i32 = 0;
const EASE_IN_OUT: i32 = 4;

impl Easing {
    fn of(v: i32) -> Self {
        match v {
            0 => Self::Instant,
            2 => Self::EaseIn,
            3 => Self::EaseOut,
            4 => Self::EaseInOut,
            _ => Self::Linear,
        }
    }

    fn apply(self, t: f64) -> f64 {
        match self {
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::EaseInOut if t < 0.5 => 2.0 * t * t,
            Self::EaseInOut => 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0,
            Self::Instant | Self::Linear => t,
        }
    }
}

fn clamp_percentage(v: i32) -> i32 {
    v.clamp(0, 100)
}

fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn quantize_strength(v: f64) -> i32 {
    if v.is_nan() || v <= 0.0 {
        0
    } else if v >= 100.0 {
        100
    } else {
        STRENGTH_STEP.max(js_round(v / STRENGTH_STEP as f64) as i32 * STRENGTH_STEP)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightLook {
    pub kind: HighlightType,
    pub strength: i32,
    pub color: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OuterGlow {
    pub color: u32,
    pub alpha: f64,
    pub blur_x: f64,
    pub blur_y: f64,
    pub strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HighlightFilter {
    Matrix([f64; 20]),
    Glow { first: OuterGlow, second: Option<OuterGlow> },
}

fn glow(color: u32, alpha: f64, blur: f64, strength: f64) -> OuterGlow {
    OuterGlow { color, alpha, blur_x: blur, blur_y: blur, strength }
}

fn color_tint(color: u32, amount: f64) -> [f64; 20] {
    let channel = |s: u32| ((color >> s) & 255) as f64 / 255.0;
    let (r, g, b) = (channel(16), channel(8), channel(0));
    let o = 0.65 * amount;
    let d = o * 0.05;
    let c = 35.0 * amount;
    [
        1.0 - o + o * r, d * g, d * b, 0.0, r * c,
        d * r, 1.0 - o + o * g, d * b, 0.0, g * c,
        d * r, d * g, 1.0 - o + o * b, 0.0, b * c,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ]
}

fn scale_matrix(t: f64, offset: f64) -> [f64; 20] {
    [t, 0.0, 0.0, 0.0, offset, 0.0, t, 0.0, 0.0, offset, 0.0, 0.0, t, 0.0, offset, 0.0, 0.0, 0.0, 1.0, 0.0]
}

impl HighlightLook {
    pub fn filter(&self) -> Option<HighlightFilter> {
        if self.strength <= 0 {
            return None;
        }
        let a = self.strength.min(100) as f64 / 100.0;
        let s = self.color & WHITE as u32;
        Some(match self.kind {
            HighlightType::Outline => HighlightFilter::Glow { first: glow(s, a, 2.0 + 2.0 * a, 2.0 + 5.0 * a), second: None },
            HighlightType::SoftGlow => {
                HighlightFilter::Glow { first: glow(s, 0.75 * a, 6.0 + 6.0 * a, 1.5 + 1.5 * a), second: None }
            }
            HighlightType::Darken => HighlightFilter::Matrix(scale_matrix(1.0 - 0.65 * a, 0.0)),
            HighlightType::ColorTint => HighlightFilter::Matrix(color_tint(s, a * if s == 0 { 1.0 } else { 1.35 })),
            HighlightType::Brighten => HighlightFilter::Matrix(scale_matrix(1.0 + 0.78 * a, 36.0 * a)),
            HighlightType::GlowWithOutline => HighlightFilter::Glow {
                first: glow(s, 0.55 * a, 14.0 + 10.0 * a, 1.5 + 1.5 * a),
                second: Some(glow(WHITE as u32, 0.9 * a, 2.0, 6.0 + 6.0 * a)),
            },
            HighlightType::Other(_) => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub alpha_multiplier: f64,
    pub click_through: bool,
    pub highlight: HighlightLook,
}

impl Look {
    pub fn layer_alpha(&self, alpha: u8) -> u8 {
        (alpha as f64 * self.alpha_multiplier).trunc() as u8
    }

    pub fn sprite_changed(&self, other: &Look) -> bool {
        self.alpha_multiplier != other.alpha_multiplier || self.click_through != other.click_through
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            alpha_multiplier: 1.0,
            click_through: false,
            highlight: HighlightLook { kind: HighlightType::Outline, strength: 0, color: WHITE as u32 },
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Transition {
    current: f64,
    start: f64,
    target: f64,
    changed_at: i32,
    easing: Easing,
    active: bool,
}

impl Transition {
    const fn new() -> Self {
        Self { current: 0.0, start: 0.0, target: 0.0, changed_at: 0, easing: Easing::Instant, active: false }
    }

    fn step(&mut self, now: i32) {
        let elapsed = now.wrapping_sub(self.changed_at).max(0);
        let t = (elapsed as f64 / TRANSITION_DURATION_MS as f64).min(1.0);
        self.current = self.start + (self.target - self.start) * self.easing.apply(t);
        if t >= 1.0 {
            self.current = self.target;
            self.active = false;
        }
    }

    fn retarget(&mut self, target: i32, easing: Easing, snap: bool, now: i32) {
        self.target = target as f64;
        self.easing = easing;
        if snap || easing == Easing::Instant || self.current == self.target {
            self.current = self.target;
            self.active = false;
        } else {
            self.start = self.current;
            self.changed_at = now;
            self.active = true;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EffectState {
    transparency: Option<WiredTransparency>,
    opacity: Transition,
    highlight: Option<WiredHighlight>,
    strength: Transition,
    animation_start: i32,
    look: Look,
}

impl Default for EffectState {
    fn default() -> Self {
        Self { transparency: None, opacity: Transition::new(), highlight: None, strength: Transition::new(), animation_start: 0, look: Look::default() }
    }
}

impl EffectState {
    pub fn look(&self) -> Look {
        self.look
    }

    pub fn transparency_data(&self) -> Option<WiredTransparency> {
        self.transparency
    }

    pub fn highlight_data(&self) -> Option<WiredHighlight> {
        self.highlight
    }

    pub fn is_animating(&self) -> bool {
        self.opacity.active || self.strength.active || self.highlight.is_some_and(|h| h.strength > 0 && h.animation != STEADY)
    }

    pub fn set_transparency(&mut self, data: WiredTransparency, initialize: bool, now: i32) {
        if self.transparency.is_some() && self.opacity.active {
            self.opacity.step(now);
        }
        let target = clamp_percentage(data.transparency);
        self.transparency = Some(WiredTransparency { transparency: target, ..data });
        self.opacity.retarget(target, Easing::of(data.easing), initialize || data.easing == INSTANT, now);
        self.publish_transparency();
        self.look.click_through = data.allow_click_through;
    }

    pub fn set_highlight(&mut self, data: WiredHighlight, initialize: bool, now: i32) {
        if self.highlight.is_some() {
            if self.strength.active {
                self.strength.step(now);
            } else {
                self.strength.current = self.highlight_strength(now);
            }
        }
        if self.highlight.is_none() || !initialize {
            self.animation_start = now;
        }
        let animation = data.animation.clamp(STEADY, PULSE);
        let easing = if animation == STEADY { data.easing.clamp(INSTANT, EASE_IN_OUT) } else { INSTANT };
        let target = clamp_percentage(data.strength);
        let stored = WiredHighlight { strength: target, color: data.color & WHITE, animation, easing, ..data };
        self.highlight = Some(stored);
        if animation != STEADY {
            self.strength.target = target as f64;
            self.strength.current = self.highlight_strength(now);
            self.strength.active = false;
        } else {
            self.strength.retarget(target, Easing::of(easing), initialize || easing == INSTANT, now);
        }
        self.look.highlight.kind = HighlightType::of(stored.highlight_type);
        self.look.highlight.color = stored.color as u32;
        self.publish_strength(self.highlight_strength(now));
    }

    pub fn update(&mut self, now: i32) -> bool {
        let before = self.look;
        if self.transparency.is_some() && self.opacity.active {
            self.opacity.step(now);
            self.publish_transparency();
        }
        if let Some(h) = self.highlight {
            if self.strength.active {
                self.strength.step(now);
                self.publish_strength(self.strength.current);
            } else if h.strength > 0 && h.animation != STEADY {
                self.publish_strength(self.highlight_strength(now));
            }
        }
        self.look != before
    }

    fn highlight_strength(&self, now: i32) -> f64 {
        let elapsed = now.wrapping_sub(self.animation_start).max(0);
        match self.highlight {
            Some(h) if h.animation == PULSE => {
                let phase = (elapsed % PULSE_PERIOD_MS) as f64 / PULSE_PERIOD_MS as f64;
                let wave = (1.0 - (phase * std::f64::consts::TAU).cos()) / 2.0;
                js_round(self.strength.target * wave)
            }
            _ => self.strength.current,
        }
    }

    fn publish_transparency(&mut self) {
        self.look.alpha_multiplier = 1.0 - self.opacity.current.clamp(0.0, 100.0) / 100.0;
    }

    fn publish_strength(&mut self, strength: f64) {
        self.look.highlight.strength = quantize_strength(strength);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transparency(value: i32, easing: i32) -> WiredTransparency {
        WiredTransparency { transparency: value, allow_click_through: true, easing }
    }

    fn highlight(strength: i32, animation: i32, easing: i32) -> WiredHighlight {
        WiredHighlight { highlight_type: 3, strength, color: 0x7f_ff8800, animation, easing }
    }

    #[test]
    fn strength_snaps_to_five_percent_steps() {
        assert_eq!(quantize_strength(f64::NAN), 0);
        assert_eq!(quantize_strength(0.4), 5);
        assert_eq!(quantize_strength(12.5), 15);
        assert_eq!(quantize_strength(12.4), 10);
        assert_eq!(quantize_strength(140.0), 100);
    }

    #[test]
    fn instant_transparency_applies_at_once() {
        let mut s = EffectState::default();
        s.set_transparency(transparency(40, 0), false, 100);
        assert_eq!(s.look().alpha_multiplier, 0.6);
        assert!(s.look().click_through);
        assert!(!s.is_animating());
    }

    #[test]
    fn eased_transparency_runs_for_half_a_second() {
        let mut s = EffectState::default();
        s.set_transparency(transparency(100, 1), false, 1000);
        assert_eq!(s.look().alpha_multiplier, 1.0);
        assert!(s.update(1250));
        assert!((s.look().alpha_multiplier - 0.5).abs() < 1e-9);
        assert!(s.update(1500));
        assert_eq!(s.look().alpha_multiplier, 0.0);
        assert!(!s.is_animating());
        assert!(!s.update(1600));
    }

    #[test]
    fn initialize_skips_the_transition() {
        let mut s = EffectState::default();
        s.set_transparency(transparency(80, 4), true, 0);
        assert!((s.look().alpha_multiplier - 0.2).abs() < 1e-9);
    }

    #[test]
    fn retarget_mid_transition_starts_from_the_current_value() {
        let mut s = EffectState::default();
        s.set_transparency(transparency(100, 1), false, 0);
        s.set_transparency(transparency(0, 1), false, 250);
        assert!((s.look().alpha_multiplier - 0.5).abs() < 1e-9);
        s.update(500);
        assert!((s.look().alpha_multiplier - 0.75).abs() < 1e-9);
    }

    #[test]
    fn pulse_follows_a_cosine_wave() {
        let mut s = EffectState::default();
        s.set_highlight(highlight(100, 1, 3), false, 0);
        assert_eq!(s.look().highlight.strength, 0);
        assert_eq!(s.look().highlight.color, 0xff8800);
        assert_eq!(s.look().highlight.kind, HighlightType::ColorTint);
        s.update(500);
        assert_eq!(s.look().highlight.strength, 100);
        s.update(250);
        assert_eq!(s.look().highlight.strength, 50);
        assert!(s.is_animating());
    }

    #[test]
    fn steady_highlight_eases_in() {
        let mut s = EffectState::default();
        s.set_highlight(highlight(80, 0, 2), false, 0);
        assert_eq!(s.look().highlight.strength, 0);
        s.update(250);
        assert_eq!(s.look().highlight.strength, 20);
        s.update(500);
        assert_eq!(s.look().highlight.strength, 80);
        assert!(!s.is_animating());
    }

    #[test]
    fn highlight_filters_follow_the_factory() {
        let look = |kind, strength, color| HighlightLook { kind, strength, color };
        assert_eq!(look(HighlightType::Darken, 0, 0).filter(), None);
        let Some(HighlightFilter::Matrix(m)) = look(HighlightType::Darken, 100, 0).filter() else { panic!() };
        assert!((m[0] - 0.35).abs() < 1e-9 && m[18] == 1.0);
        let Some(HighlightFilter::Matrix(m)) = look(HighlightType::Brighten, 50, 0).filter() else { panic!() };
        assert!((m[0] - 1.39).abs() < 1e-9 && (m[4] - 18.0).abs() < 1e-9);
        let Some(HighlightFilter::Glow { first, second }) = look(HighlightType::GlowWithOutline, 100, 0xff0000).filter() else { panic!() };
        assert_eq!((first.color, first.blur_x, second.map(|g| g.color)), (0xff0000, 24.0, Some(0xFFFFFF)));
        assert_eq!(look(HighlightType::Other(9), 50, 0).filter(), None);
    }
}
