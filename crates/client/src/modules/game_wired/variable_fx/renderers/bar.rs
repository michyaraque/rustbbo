use super::super::animation::{AnimatedPaintColor, AnimatedScalar, ColorSource, Dynamics};
use super::super::bitmap::Bitmap;
use super::super::model::{Context, Frame};

const FILL_COLOR_TRANSITION_MS: f64 = 300.0;

#[derive(Debug, Clone, Copy)]
pub struct BarView {
    pub filled: i32,
    pub fill_argb: u32,
    pub now: f64,
}

pub trait BarKind {
    fn frame_size(&self) -> (i32, i32);
    fn progress_pixel_width(&self) -> i32;
    fn render(&mut self, target: &mut Bitmap, view: BarView);
    fn has_specific_change(&self, _filled: i32, _now: f64) -> bool {
        false
    }
    fn did_render(&mut self, _now: f64) {}
    fn is_continuous(&self, _filled: i32) -> bool {
        false
    }
}

pub struct Bar<K> {
    kind: K,
    ctx: Context,
    progress: AnimatedScalar,
    fill: AnimatedPaintColor,
    frame: Frame,
    initialized: bool,
    last_fill: Option<u32>,
    last_width: i32,
}

impl<K: BarKind> Bar<K> {
    pub fn new(kind: K, ctx: Context) -> Self {
        Self {
            kind,
            ctx,
            progress: AnimatedScalar::new(Dynamics { acceleration: 1e-5, max_speed: 0.003, settle_epsilon: 1e-4, deceleration: 8e-6 }),
            fill: AnimatedPaintColor::new(FILL_COLOR_TRANSITION_MS),
            frame: Frame::default(),
            initialized: false,
            last_fill: None,
            last_width: -1,
        }
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    fn source(&self) -> ColorSource<'_> {
        ColorSource {
            color: self.ctx.config.color,
            extra: &self.ctx.config.extra,
            progress: self.progress.value(),
            status_extra: &self.ctx.status.extra,
        }
    }

    pub fn filled(&self) -> i32 {
        let width = self.kind.progress_pixel_width();
        ((self.progress.value() * width as f64) as i32).clamp(0, width.max(0)).min(width)
    }

    pub fn is_continuous(&self) -> bool {
        self.kind.is_continuous(self.filled())
    }

    pub fn update_data(&mut self, ctx: Context, now: f64) {
        let snap = !self.initialized || ctx.status.is_initialize;
        self.ctx = ctx;
        if snap {
            self.progress.snap_to(self.ctx.progress, now);
            let mut fill = self.fill;
            fill.snap_to(self.source(), now);
            self.fill = fill;
            self.initialized = true;
            return;
        }
        self.progress.set_target(self.ctx.progress, now);
        let mut fill = self.fill;
        fill.set_target(self.source(), now);
        self.fill = fill;
    }

    fn has_render_change(&self, now: f64) -> bool {
        let filled = self.filled();
        let (w, h) = self.kind.frame_size();
        if self.frame.bitmap.is_none() || self.frame.width() != w || self.frame.height() != h || filled != self.last_width {
            return true;
        }
        (Some(self.fill.value()) != self.last_fill && (filled > 0 || self.last_width > 0)) || self.kind.has_specific_change(filled, now)
    }

    pub fn needs_update(&self, now: f64) -> bool {
        self.has_render_change(now) || self.progress.needs_update(self.kind.progress_pixel_width() as f64) || self.fill.needs_update()
    }

    pub fn update(&mut self, now: f64) -> bool {
        self.progress.update(now);
        let mut fill = self.fill;
        fill.update(self.source(), now);
        self.fill = fill;
        if !self.has_render_change(now) {
            return false;
        }
        let (w, h) = self.kind.frame_size();
        if self.frame.ensure(w, h) {
            self.last_fill = None;
            self.last_width = -1;
        }
        let view = BarView { filled: self.filled(), fill_argb: self.fill.argb(), now };
        if let Some(bitmap) = self.frame.bitmap.as_mut() {
            self.kind.render(bitmap, view);
        }
        self.last_fill = Some(self.fill.value());
        self.last_width = view.filled;
        self.kind.did_render(now);
        self.frame.update_id = self.frame.update_id.wrapping_add(1);
        true
    }
}
