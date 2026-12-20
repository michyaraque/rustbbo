use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSample {
    pub level: i32,
    pub progress: f64,
    pub is_maxed: bool,
    pub max_level: Option<i32>,
}

impl PathSample {
    pub(super) fn new(level: f64, progress: f64, is_maxed: bool, max_level: Option<f64>) -> Self {
        Self {
            level: if !level.is_finite() || level < 0.0 { 0 } else { js_int(level) },
            progress: if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 },
            is_maxed,
            max_level: max_level.filter(|v| v.is_finite() && *v >= 0.0).map(js_int),
        }
    }

    pub(super) fn path(&self) -> f64 {
        if self.is_maxed && self.progress >= 1.0 { self.level as f64 } else { self.level as f64 + self.progress }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PathAnimator {
    pub(super) path: AnimatedScalar,
    pub(super) target: PathSample,
}

impl Default for PathAnimator {
    fn default() -> Self {
        Self { path: AnimatedScalar::new(Dynamics { acceleration: 8e-6, max_speed: 0.02, settle_epsilon: 1e-4, deceleration: 6e-6 }), target: PathSample::new(0.0, 0.0, false, None) }
    }
}

impl PathAnimator {
    pub(super) fn displayed(&self) -> (i32, f64) {
        let value = self.path.value();
        if (value - self.target.path()).abs() <= PROGRESS_EPSILON {
            return (self.target.level, self.target.progress);
        }
        let s = if value.is_finite() { value.max(0.0) } else { 0.0 };
        let level = s.floor() as i32;
        let fraction = s - level as f64;
        if fraction <= PROGRESS_EPSILON {
            (level, 0.0)
        } else if 1.0 - fraction <= PROGRESS_EPSILON {
            (level + 1, 0.0)
        } else {
            (level, fraction)
        }
    }

    pub fn level(&self) -> i32 {
        self.displayed().0
    }

    pub fn progress(&self) -> f64 {
        self.displayed().1
    }

    pub fn path(&self) -> f64 {
        self.path.value()
    }

    pub(super) fn snap_to(&mut self, sample: PathSample, now: f64) {
        self.target = sample;
        self.path.snap_to(sample.path(), now);
    }

    pub(super) fn set_target(&mut self, sample: PathSample, now: f64) {
        self.target = sample;
        self.path.set_target(sample.path(), now);
    }
}

pub(super) fn sample_of(ctx: &Context) -> PathSample {
    let level = parse_number(fx_extra(&ctx.status.extra, "current_level")).unwrap_or(f64::NAN);
    let max = parse_number(fx_extra(&ctx.status.extra, "max_level"));
    let maxed = fx_extra(&ctx.status.extra, "is_maxed").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let (v, lo, hi) = (ctx.status.value, ctx.min, ctx.max);
    let progress = if maxed && v.is_finite() && lo.is_finite() && hi.is_finite() && lo == hi && v >= hi { 1.0 } else { ctx.progress };
    PathSample::new(level, progress, maxed, max)
}
