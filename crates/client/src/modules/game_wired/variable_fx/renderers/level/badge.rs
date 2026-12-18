use super::*;

pub(super) fn displayed_status_extra(status: &FxExtra, level: i32) -> FxExtra {
    let mut out: FxExtra = Vec::with_capacity(4);
    for key in ["max_level", "is_maxed"] {
        if let Some(v) = fx_extra(status, key) {
            out.push((key.into(), v.into()));
        }
    }
    out.push(("current_level".into(), level.to_string()));
    if let Some(v) = fx_extra(status, "delegated_color") {
        out.push(("delegated_color".into(), v.into()));
    }
    out
}

pub(super) struct BadgeSource {
    pub(super) background_and_frame: Bitmap,
    pub(super) frame: Bitmap,
    pub(super) darkening: Bitmap,
    pub(super) lighting: Bitmap,
}

pub(super) struct BadgeRender {
    pub(super) background_and_frame: Bitmap,
    pub(super) source: Rc<BadgeSource>,
}

pub(super) struct BadgePainter {
    pub(super) numbers: Rc<Bitmap>,
    pub(super) background: Option<Bitmap>,
    pub(super) darkening: Bitmap,
    pub(super) frame: Bitmap,
    pub(super) lighting: Bitmap,
    pub(super) sources: RefCell<AHashMap<usize, Rc<BadgeSource>>>,
}

pub(super) fn normalized(source: &Bitmap, rect: Rect) -> Bitmap {
    let mut out = Bitmap::new(rect.w, rect.h);
    let mut c = Composer::new(&mut out);
    c.clear();
    c.draw_layer(source, -rect.x, -rect.y, Blend::Normal, 255, None);
    out
}

pub(super) fn sliced(source: &Bitmap, width: i32, height: i32) -> Bitmap {
    let mut out = Bitmap::new(width, height);
    let mut c = Composer::new(&mut out);
    c.clear();
    c.draw_three_slice(source, THREE_SLICE_WIDTH, THREE_SLICE_WIDTH, width, 0, 0, Blend::Normal, 255, None, None);
    out
}

pub fn badge_width(digits: usize) -> i32 {
    let n = digits.max(1) as i32;
    if n == 1 { SINGLE_DIGIT_FRAME_WIDTH } else { MULTI_DIGIT_NUMBER_X + n * DIGIT_WIDTH + MULTI_DIGIT_RIGHT_PADDING }
}

pub(super) struct BadgeAssets {
    pub(super) background: Option<Rc<Bitmap>>,
    pub(super) darkening: Rc<Bitmap>,
    pub(super) frame: Rc<Bitmap>,
    pub(super) lighting: Rc<Bitmap>,
    pub(super) numbers: Rc<Bitmap>,
}

impl BadgePainter {
    pub(super) fn new(assets: BadgeAssets, rect: Rect) -> Self {
        Self {
            numbers: assets.numbers,
            background: assets.background.map(|b| normalized(&b, rect)),
            darkening: normalized(&assets.darkening, rect),
            frame: normalized(&assets.frame, rect),
            lighting: normalized(&assets.lighting, rect),
            sources: RefCell::new(AHashMap::new()),
        }
    }

    pub(super) fn source(&self, digits: usize) -> Rc<BadgeSource> {
        let n = digits.max(1);
        if n > MAX_SHARED_BADGE_PREBAKE_DIGITS {
            return Rc::new(self.create_source(n));
        }
        self.sources.borrow_mut().entry(n).or_insert_with(|| Rc::new(self.create_source(n))).clone()
    }

    pub(super) fn create_source(&self, digits: usize) -> BadgeSource {
        let (w, h) = (badge_width(digits), self.frame.height);
        let mut background_and_frame = Bitmap::new(w, h);
        {
            let mut c = Composer::new(&mut background_and_frame);
            c.clear();
            if let Some(bg) = &self.background {
                c.draw_three_slice(bg, THREE_SLICE_WIDTH, THREE_SLICE_WIDTH, w, 0, 0, Blend::Normal, 255, None, None);
            }
            c.draw_three_slice(&self.frame, THREE_SLICE_WIDTH, THREE_SLICE_WIDTH, w, 0, 0, Blend::Normal, 255, None, None);
        }
        BadgeSource {
            background_and_frame,
            frame: sliced(&self.frame, w, h),
            darkening: sliced(&self.darkening, w, h),
            lighting: sliced(&self.lighting, w, h),
        }
    }

    pub(super) fn render(&self, digits: usize, argb: u32) -> BadgeRender {
        let source = self.source(digits);
        let mut out = Bitmap::new(source.background_and_frame.width, source.background_and_frame.height);
        {
            let mut c = Composer::new(&mut out);
            c.clear();
            c.draw_layer(&source.background_and_frame, 0, 0, Blend::Normal, 255, None);
            c.draw_tinted_layer(&source.frame, 0, 0, argb, Blend::Normal, 255, None);
        }
        BadgeRender { background_and_frame: out, source }
    }

    pub(super) fn draw(&self, c: &mut Composer, render: &BadgeRender, text: &str, x: i32, y: i32) {
        c.draw_layer(&render.background_and_frame, x, y, Blend::Normal, 255, None);
        let start = if text.chars().count() == 1 { SINGLE_DIGIT_NUMBER_X } else { MULTI_DIGIT_NUMBER_X };
        for (o, ch) in text.chars().enumerate() {
            let d = ch.to_digit(10).map_or(0, |d| d as i32);
            let cx = x + start + o as i32 * DIGIT_WIDTH;
            let cy = y + NUMBER_Y;
            c.draw_layer(
                &self.numbers,
                cx - d * DIGIT_WIDTH,
                cy,
                Blend::Normal,
                255,
                Some(Rect::new(cx, cy, DIGIT_WIDTH, self.numbers.height)),
            );
        }
        c.draw_layer(&render.source.darkening, x, y, Blend::Multiply, 255, None);
        c.draw_layer(&render.source.lighting, x, y, Blend::Add, 255, None);
    }
}
