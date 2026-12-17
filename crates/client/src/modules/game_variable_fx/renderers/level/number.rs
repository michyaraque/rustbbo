use super::*;

pub(super) struct NumberPainter {
    pub(super) numbers: Rc<Bitmap>,
    pub(super) texts: RefCell<AHashMap<String, Rc<Bitmap>>>,
}

impl NumberPainter {
    pub(super) fn text(&self, text: &str) -> Rc<Bitmap> {
        if let Some(b) = self.texts.borrow().get(text) {
            return b.clone();
        }
        let mut out = Bitmap::new(measure(text).max(1), GLYPH_HEIGHT);
        {
            let mut c = Composer::new(&mut out);
            c.clear();
            let mut x = 0;
            for g in glyphs(text) {
                c.draw_layer(&self.numbers, x - g.source_x, 0, Blend::Normal, 255, Some(Rect::new(x, 0, g.width, GLYPH_HEIGHT)));
                x += g.width + GLYPH_SPACING_X;
            }
        }
        let out = Rc::new(out);
        let mut texts = self.texts.borrow_mut();
        if texts.len() >= TEXT_CACHE_LIMIT {
            texts.clear();
        }
        texts.insert(text.to_string(), out.clone());
        out
    }

    pub(super) fn draw(&self, c: &mut Composer, plan: &Plan, x: i32, y: i32) {
        let mut at = x;
        for (text, width) in &plan.parts {
            c.draw_layer(&self.text(text), at, y, Blend::Normal, 255, None);
            at += width + GLYPH_SPACING_X;
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct NumberTarget {
    pub(super) max_value: i32,
    pub(super) sample: Option<PathSample>,
    pub(super) value: i32,
}

#[derive(Debug, Clone, Default)]
pub struct NumberProgress {
    pub(super) initialized: bool,
    pub(super) source_max: String,
    pub(super) source_path: f64,
    pub(super) source_value: i32,
    pub(super) target: NumberTarget,
    pub(super) target_max: String,
    pub(super) target_path: f64,
    pub(super) target_value: i32,
}

pub(super) const PATH_EPSILON: f64 = 1e-4;

pub(super) fn normalize_number(v: f64) -> i32 {
    if v.is_finite() { js_int(v).max(0) } else { 0 }
}

pub(super) fn normalize_path(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

impl NumberProgress {
    pub(super) fn snap_to(&mut self, max: f64, sample: PathSample, value: f64) {
        self.target = NumberTarget { max_value: normalize_number(max), sample: Some(sample), value: normalize_number(value) };
        self.target_path = sample.path();
        self.target_value = self.target.value;
        self.target_max = self.target.max_value.to_string();
        self.source_path = self.target_path;
        self.source_value = self.target_value;
        self.source_max = self.target_max.clone();
        self.initialized = true;
    }

    pub(super) fn set_target(&mut self, max: f64, sample: PathSample, value: f64, path: f64) {
        if !self.initialized {
            self.snap_to(max, sample, value);
            return;
        }
        let (current, max_text) = self.display(path);
        self.source_path = normalize_path(path);
        self.source_value = current.parse().unwrap_or(0);
        self.source_max = max_text;
        self.target = NumberTarget { max_value: normalize_number(max), sample: Some(sample), value: normalize_number(value) };
        self.target_path = sample.path();
        self.target_value = self.target.value;
        self.target_max = self.target.max_value.to_string();
    }

    pub fn display(&self, path: f64) -> (String, String) {
        let p = normalize_path(path);
        (self.current_value(p).to_string(), self.max_text(p))
    }

    pub(super) fn is_at_target(&self, path: f64) -> bool {
        (normalize_path(path) - self.target_path).abs() <= PATH_EPSILON
    }

    pub(super) fn current_value(&self, path: f64) -> i32 {
        let span = self.target_path - self.source_path;
        if span.abs() <= PATH_EPSILON {
            return self.target_value;
        }
        let t = ((path - self.source_path) / span).clamp(0.0, 1.0);
        let v = self.source_value as f64 + (self.target_value - self.source_value) as f64 * t;
        if t >= 1.0 - PATH_EPSILON {
            self.target_value
        } else if t <= PATH_EPSILON {
            self.source_value
        } else {
            js_int(v)
        }
    }

    pub(super) fn max_text(&self, path: f64) -> String {
        let span = self.target_path - self.source_path;
        if span.abs() <= PATH_EPSILON {
            return self.target_max.clone();
        }
        if span > 0.0 {
            let boundary = self.source_path.floor() + 1.0;
            if path < boundary - PATH_EPSILON {
                self.source_max.clone()
            } else if path >= self.target_segment_start() - PATH_EPSILON {
                self.target_max.clone()
            } else {
                ELLIPSIS.into()
            }
        } else {
            let source_floor = self.source_path.floor();
            let target_next = self.target_path.floor() + 1.0;
            if path >= source_floor + PATH_EPSILON {
                self.source_max.clone()
            } else if path <= target_next + PATH_EPSILON {
                self.target_max.clone()
            } else {
                ELLIPSIS.into()
            }
        }
    }

    pub(super) fn target_segment_start(&self) -> f64 {
        let progress = self.target.sample.map_or(0.0, |s| s.progress);
        if progress <= PATH_EPSILON && self.target_path > 0.0 { self.target_path - 1.0 } else { self.target_path.floor() }
    }
}
