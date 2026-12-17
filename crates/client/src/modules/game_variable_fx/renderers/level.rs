use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::{FxExtra, fx_extra};

use super::super::animation::AnimatedScalar;
use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::color::{format_rgb, js_int, paint_color, parse_number, target_paint_color};
use super::super::composer::Composer;
use super::super::ids::{ColorType, RendererClass, RendererType, resolve_class};
use super::super::model::{ConfigData, Context, Frame};
use super::classic::classic_frame_width;
use super::{Prebake, Renderer, prebake};

const PROGRESS_EPSILON: f64 = 1e-6;
const MAX_SHARED_BADGE_PREBAKE_DIGITS: usize = 5;
const DIGIT_WIDTH: i32 = 8;
const NUMBER_Y: i32 = 5;
const SINGLE_DIGIT_NUMBER_X: i32 = 7;
const MULTI_DIGIT_NUMBER_X: i32 = 6;
const SINGLE_DIGIT_FRAME_WIDTH: i32 = 21;
const MULTI_DIGIT_RIGHT_PADDING: i32 = 5;
const THREE_SLICE_WIDTH: i32 = 10;
const TEXT_CACHE_LIMIT: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSample {
    pub level: i32,
    pub progress: f64,
    pub is_maxed: bool,
    pub max_level: Option<i32>,
}

impl PathSample {
    fn new(level: f64, progress: f64, is_maxed: bool, max_level: Option<f64>) -> Self {
        Self {
            level: if !level.is_finite() || level < 0.0 { 0 } else { js_int(level) },
            progress: if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 },
            is_maxed,
            max_level: max_level.filter(|v| v.is_finite() && *v >= 0.0).map(js_int),
        }
    }

    fn path(&self) -> f64 {
        if self.is_maxed && self.progress >= 1.0 { self.level as f64 } else { self.level as f64 + self.progress }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PathAnimator {
    path: AnimatedScalar,
    target: PathSample,
}

impl Default for PathAnimator {
    fn default() -> Self {
        Self { path: AnimatedScalar::new(8e-6, 0.02, 1e-4, 6e-6), target: PathSample::new(0.0, 0.0, false, None) }
    }
}

impl PathAnimator {
    fn displayed(&self) -> (i32, f64) {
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

    fn snap_to(&mut self, sample: PathSample, now: f64) {
        self.target = sample;
        self.path.snap_to(sample.path(), now);
    }

    fn set_target(&mut self, sample: PathSample, now: f64) {
        self.target = sample;
        self.path.set_target(sample.path(), now);
    }
}

fn sample_of(ctx: &Context) -> PathSample {
    let level = parse_number(fx_extra(&ctx.status.extra, "current_level")).unwrap_or(f64::NAN);
    let max = parse_number(fx_extra(&ctx.status.extra, "max_level"));
    let maxed = fx_extra(&ctx.status.extra, "is_maxed").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let (v, lo, hi) = (ctx.status.value, ctx.min, ctx.max);
    let progress = if maxed && v.is_finite() && lo.is_finite() && hi.is_finite() && lo == hi && v >= hi { 1.0 } else { ctx.progress };
    PathSample::new(level, progress, maxed, max)
}

fn displayed_status_extra(status: &FxExtra, level: i32) -> FxExtra {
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

struct BadgeSource {
    background_and_frame: Bitmap,
    frame: Bitmap,
    darkening: Bitmap,
    lighting: Bitmap,
}

struct BadgeRender {
    background_and_frame: Bitmap,
    source: Rc<BadgeSource>,
}

struct BadgePainter {
    numbers: Rc<Bitmap>,
    background: Option<Bitmap>,
    darkening: Bitmap,
    frame: Bitmap,
    lighting: Bitmap,
    sources: RefCell<AHashMap<usize, Rc<BadgeSource>>>,
}

fn normalized(source: &Bitmap, rect: Rect) -> Bitmap {
    let mut out = Bitmap::new(rect.w, rect.h);
    let mut c = Composer::new(&mut out);
    c.clear();
    c.draw_layer(source, -rect.x, -rect.y, Blend::Normal, 255, None);
    out
}

fn sliced(source: &Bitmap, width: i32, height: i32) -> Bitmap {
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

struct BadgeAssets {
    background: Option<Rc<Bitmap>>,
    darkening: Rc<Bitmap>,
    frame: Rc<Bitmap>,
    lighting: Rc<Bitmap>,
    numbers: Rc<Bitmap>,
}

impl BadgePainter {
    fn new(assets: BadgeAssets, rect: Rect) -> Self {
        Self {
            numbers: assets.numbers,
            background: assets.background.map(|b| normalized(&b, rect)),
            darkening: normalized(&assets.darkening, rect),
            frame: normalized(&assets.frame, rect),
            lighting: normalized(&assets.lighting, rect),
            sources: RefCell::new(AHashMap::new()),
        }
    }

    fn source(&self, digits: usize) -> Rc<BadgeSource> {
        let n = digits.max(1);
        if n > MAX_SHARED_BADGE_PREBAKE_DIGITS {
            return Rc::new(self.create_source(n));
        }
        self.sources.borrow_mut().entry(n).or_insert_with(|| Rc::new(self.create_source(n))).clone()
    }

    fn create_source(&self, digits: usize) -> BadgeSource {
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

    fn render(&self, digits: usize, argb: u32) -> BadgeRender {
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

    fn draw(&self, c: &mut Composer, render: &BadgeRender, text: &str, x: i32, y: i32) {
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

const GLYPH_HEIGHT: i32 = 9;
const GLYPH_SPACING_X: i32 = -1;
const ELLIPSIS: &str = "...";

#[derive(Debug, Clone, Copy)]
struct Glyph {
    source_x: i32,
    width: i32,
}

fn glyph(text: &str) -> Option<Glyph> {
    let (source_x, width) = match text {
        "0" => (0, 7),
        "1" => (8, 4),
        "2" => (13, 7),
        "3" => (21, 7),
        "4" => (29, 7),
        "5" => (37, 7),
        "6" => (45, 7),
        "7" => (53, 7),
        "8" => (61, 7),
        "9" => (69, 7),
        "/" => (77, 12),
        "..." => (90, 8),
        _ => return None,
    };
    Some(Glyph { source_x, width })
}

fn glyphs(text: &str) -> Vec<Glyph> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix(ELLIPSIS) {
            out.extend(glyph(ELLIPSIS));
            rest = tail;
            continue;
        }
        let ch = rest.chars().next().map_or(1, char::len_utf8);
        out.extend(glyph(&rest[..ch]));
        rest = &rest[ch..];
    }
    out
}

fn measure(text: &str) -> i32 {
    let g = glyphs(text);
    if g.is_empty() {
        return 0;
    }
    g.iter().map(|g| g.width).sum::<i32>() + GLYPH_SPACING_X * (g.len() as i32 - 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub key: String,
    parts: Vec<(String, i32)>,
    pub width: i32,
}

fn plan(key: String, texts: &[&str]) -> Plan {
    let parts: Vec<(String, i32)> = texts.iter().filter(|t| !t.is_empty()).map(|t| (t.to_string(), measure(t))).collect();
    let width = if parts.is_empty() { 0 } else { parts.iter().map(|p| p.1).sum::<i32>() + GLYPH_SPACING_X * (parts.len() as i32 - 1) };
    Plan { key, parts, width }
}

pub fn render_plan(current: &str, max: &str, available: i32) -> Plan {
    let available = available.max(0);
    let full = plan(format!("full:{current}/{max}"), &[current, "/", max]);
    if full.width <= available {
        return full;
    }
    let only = plan(format!("current:{current}"), &[current]);
    if only.width <= available {
        return only;
    }
    for n in (1..=current.len()).rev() {
        let prefix = &current[..n];
        let p = plan(format!("truncated:{prefix}..."), &[prefix, ELLIPSIS]);
        if p.width <= available {
            return p;
        }
    }
    let dots = plan("truncated:...".into(), &[ELLIPSIS]);
    if dots.width <= available { dots } else { Plan { key: "empty".into(), parts: Vec::new(), width: 0 } }
}

struct NumberPainter {
    numbers: Rc<Bitmap>,
    texts: RefCell<AHashMap<String, Rc<Bitmap>>>,
}

impl NumberPainter {
    fn text(&self, text: &str) -> Rc<Bitmap> {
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

    fn draw(&self, c: &mut Composer, plan: &Plan, x: i32, y: i32) {
        let mut at = x;
        for (text, width) in &plan.parts {
            c.draw_layer(&self.text(text), at, y, Blend::Normal, 255, None);
            at += width + GLYPH_SPACING_X;
        }
    }
}

#[derive(Debug, Clone, Default)]
struct NumberTarget {
    max_value: i32,
    sample: Option<PathSample>,
    value: i32,
}

#[derive(Debug, Clone, Default)]
pub struct NumberProgress {
    initialized: bool,
    source_max: String,
    source_path: f64,
    source_value: i32,
    target: NumberTarget,
    target_max: String,
    target_path: f64,
    target_value: i32,
}

const PATH_EPSILON: f64 = 1e-4;

fn normalize_number(v: f64) -> i32 {
    if v.is_finite() { js_int(v).max(0) } else { 0 }
}

fn normalize_path(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

impl NumberProgress {
    fn snap_to(&mut self, max: f64, sample: PathSample, value: f64) {
        self.target = NumberTarget { max_value: normalize_number(max), sample: Some(sample), value: normalize_number(value) };
        self.target_path = sample.path();
        self.target_value = self.target.value;
        self.target_max = self.target.max_value.to_string();
        self.source_path = self.target_path;
        self.source_value = self.target_value;
        self.source_max = self.target_max.clone();
        self.initialized = true;
    }

    fn set_target(&mut self, max: f64, sample: PathSample, value: f64, path: f64) {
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

    fn is_at_target(&self, path: f64) -> bool {
        (normalize_path(path) - self.target_path).abs() <= PATH_EPSILON
    }

    fn current_value(&self, path: f64) -> i32 {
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

    fn max_text(&self, path: f64) -> String {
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

    fn target_segment_start(&self) -> f64 {
        let progress = self.target.sample.map_or(0.0, |s| s.progress);
        if progress <= PATH_EPSILON && self.target_path > 0.0 { self.target_path - 1.0 } else { self.target_path.floor() }
    }
}

struct Details {
    background: Rc<Bitmap>,
    backgrounds: RefCell<AHashMap<usize, Rc<Bitmap>>>,
    numbers: NumberPainter,
}

pub struct LevelPrebake {
    badge: BadgePainter,
    details: Option<Details>,
    progress_config: OnceCell<Option<Rc<ConfigData>>>,
}

const DETAILS_BADGE_X: i32 = 5;
const DETAILS_BADGE_Y: i32 = 4;
const DETAILS_BADGE_SIZE: i32 = 21;
const DETAILS_BAR_SPACING_X: i32 = 3;
const DETAILS_BAR_Y: i32 = 19;
const DETAILS_NUMBER_Y: i32 = 7;
const DETAILS_FRAME_RIGHT_PADDING: i32 = 6;
const DETAILS_FRAME_HEIGHT: i32 = 29;
const DETAILS_SLICE_LEFT: i32 = DETAILS_BADGE_X + DETAILS_BADGE_SIZE + DETAILS_BAR_SPACING_X;
const PROGRESS_FRAME_HEIGHT: i32 = 21;
const PROGRESS_BAR_OVERLAP_WIDTH: i32 = 3;

impl Details {
    fn background(&self, digits: usize, width: i32) -> Rc<Bitmap> {
        let create = || {
            let mut out = Bitmap::new(width.max(1), DETAILS_FRAME_HEIGHT);
            let mut c = Composer::new(&mut out);
            c.clear();
            c.draw_three_slice(
                &self.background,
                DETAILS_SLICE_LEFT,
                DETAILS_FRAME_RIGHT_PADDING,
                width.max(1),
                0,
                0,
                Blend::Normal,
                255,
                None,
                None,
            );
            Rc::new(out)
        };
        let n = digits.max(1);
        if n > MAX_SHARED_BADGE_PREBAKE_DIGITS {
            return create();
        }
        self.backgrounds.borrow_mut().entry(n).or_insert_with(create).clone()
    }
}

fn level_prebake(ctx: &Context, details: bool) -> Result<Rc<LevelPrebake>, String> {
    prebake(
        &ctx.config,
        |p| match p {
            Prebake::Level(c) => Some(c.clone()),
            _ => None,
        },
        || {
            let metallic = paint_color(ctx.config.color, &ctx.config.extra).metallic;
            let prefix = if details { "variablefx_level_details" } else { "variablefx_level_with_progress" };
            let description = if details { "level details" } else { "level with progress" };
            let layer = |part: &str| ctx.layer(&format!("{prefix}_{part}"), description);
            let assets = BadgeAssets {
                background: if details { None } else { Some(layer("background")?) },
                darkening: layer(if metallic { "darkening_metallic" } else { "darkening" })?,
                frame: layer("frame")?,
                lighting: layer(if metallic { "lighting_metallic" } else { "lighting" })?,
                numbers: ctx.layer("variablefx_numbers_large", description)?,
            };
            let (rect, details) = if details {
                let parts = Details {
                    background: layer("background")?,
                    backgrounds: RefCell::new(AHashMap::new()),
                    numbers: NumberPainter {
                        numbers: ctx.layer("variablefx_numbers_small", description)?,
                        texts: RefCell::new(AHashMap::new()),
                    },
                };
                (Rect::new(DETAILS_BADGE_X, DETAILS_BADGE_Y, DETAILS_BADGE_SIZE, DETAILS_BADGE_SIZE), Some(parts))
            } else {
                (Rect::new(0, 0, 21, PROGRESS_FRAME_HEIGHT), None)
            };
            Ok(Prebake::Level(Rc::new(LevelPrebake { badge: BadgePainter::new(assets, rect), details, progress_config: OnceCell::new() })))
        },
    )
}

fn delegated_color(color: ColorType) -> ColorType {
    if color == ColorType::DynamicLevelling { ColorType::DynamicDelegated } else { color }
}

struct LevelCore {
    ctx: Context,
    prebake: Rc<LevelPrebake>,
    progress_config: Option<Rc<ConfigData>>,
    progress: Option<Box<Renderer>>,
    path: PathAnimator,
    initialized: bool,
    badge: Option<(String, BadgeRender)>,
    frame: Frame,
    signature: Option<(i32, i32, i32, u32)>,
}

impl LevelCore {
    fn text(&self) -> String {
        self.path.level().to_string()
    }

    fn digits(&self) -> usize {
        self.text().len().max(1)
    }

    fn frame_argb(&self) -> u32 {
        let extra = displayed_status_extra(&self.ctx.status.extra, self.path.level());
        0xFF00_0000 | target_paint_color(self.ctx.config.color, &self.ctx.config.extra, self.path.progress(), &extra).rgb
    }

    fn progress_status_extra(&self, config: &ConfigData) -> FxExtra {
        if config.color != ColorType::DynamicDelegated {
            let delegated =
                (config.color == ColorType::DynamicTeamColor).then(|| fx_extra(&self.ctx.status.extra, "delegated_color")).flatten();
            return delegated.map(|v| vec![("delegated_color".to_string(), v.to_string())]).unwrap_or_default();
        }
        vec![("delegated_color".to_string(), format_rgb(self.frame_argb() & 0xFF_FFFF))]
    }

    fn progress_context(&self) -> Option<Context> {
        let config = self.progress_config.clone()?;
        let extra = self.progress_status_extra(&config);
        Some(Context::synthetic(self.ctx.assets.clone(), config, self.path.progress(), extra))
    }

    fn update_progress_data(&mut self, now: f64) {
        if let (Some(ctx), Some(r)) = (self.progress_context(), self.progress.as_mut()) {
            r.update_data(ctx, now);
        }
    }

    fn update_path(&mut self, ctx: &Context, now: f64) -> PathSample {
        let sample = sample_of(ctx);
        if !self.initialized || ctx.status.is_initialize {
            self.path.snap_to(sample, now);
            self.initialized = true;
        } else {
            self.path.set_target(sample, now);
        }
        sample
    }

    fn badge(&mut self) -> &BadgeRender {
        let key = format!("{}:{}", self.digits(), self.frame_argb());
        if self.badge.as_ref().is_none_or(|(k, _)| *k != key) {
            let render = self.prebake.badge.render(self.digits(), self.frame_argb());
            self.badge = Some((key, render));
        }
        &self.badge.as_ref().expect("badge render").1
    }

    fn progress_frame(&self) -> (i32, i32) {
        self.progress.as_ref().map_or((0, 0), |r| (r.frame().width(), r.frame().height()))
    }
}

pub struct LevelWithProgress {
    core: LevelCore,
}

impl LevelWithProgress {
    pub fn new(ctx: &Context, now: f64) -> Result<Self, String> {
        let prebake = level_prebake(ctx, false)?;
        let mut core = LevelCore {
            ctx: ctx.clone(),
            prebake: prebake.clone(),
            progress_config: None,
            progress: None,
            path: PathAnimator::default(),
            initialized: false,
            badge: None,
            frame: Frame::default(),
            signature: None,
        };
        let sub = fx_extra(&ctx.config.extra, "sub_renderer")
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(js_int);
        if let Some(id) = sub
            && let Some(kind) = RendererType::from_id(id)
            && Some(kind) != ctx.config.renderer
            && let Some(class) = resolve_class(&ctx.assets.mappings, id, Some(super::super::ids::Category::ProgressBar), Some(kind))
        {
            let config = prebake
                .progress_config
                .get_or_init(|| {
                    Some(Rc::new(ConfigData::progress_bar(
                        kind,
                        ctx.config.width,
                        delegated_color(ctx.config.color),
                        ctx.config.extra.clone(),
                        &ctx.config,
                        id,
                    )))
                })
                .clone();
            core.progress_config = config;
            if let Some(pctx) = core.progress_context() {
                core.progress = Some(Box::new(Renderer::of_class(class, &pctx, now)?));
            }
        }
        Ok(Self { core })
    }

    fn badge_width(&self) -> i32 {
        badge_width(self.core.digits())
    }

    fn progress_x(&self) -> i32 {
        (self.badge_width() - PROGRESS_BAR_OVERLAP_WIDTH).max(0)
    }

    fn size(&self) -> (i32, i32) {
        let (pw, ph) = self.core.progress_frame();
        let w = if pw <= 0 { self.badge_width() } else { self.progress_x() + pw };
        (w, PROGRESS_FRAME_HEIGHT.max(ph))
    }

    fn signature(&self) -> (i32, i32, i32, u32) {
        let (w, h) = self.size();
        (w, h, self.core.path.level(), self.core.frame_argb())
    }

    fn has_render_change(&self) -> bool {
        let (w, h) = self.size();
        self.core.frame.bitmap.is_none()
            || self.core.frame.width() != w
            || self.core.frame.height() != h
            || Some(self.signature()) != self.core.signature
    }

    fn pixel_scale(&self) -> f64 {
        self.core.progress.as_ref().map_or(self.badge_width(), |r| r.frame().width()).max(1) as f64
    }

    pub fn frame(&self) -> &Frame {
        &self.core.frame
    }

    pub fn is_continuous(&self) -> bool {
        self.core.progress.as_ref().is_some_and(|r| r.is_continuous())
    }

    pub fn update_data(&mut self, ctx: Context, now: f64) {
        self.core.update_path(&ctx, now);
        self.core.ctx = ctx;
        self.core.update_progress_data(now);
    }

    pub fn needs_update(&self, now: f64) -> bool {
        self.core.path.path.needs_update(self.pixel_scale())
            || self.core.progress.as_ref().is_some_and(|r| r.needs_update(now))
            || self.has_render_change()
    }

    pub fn update(&mut self, now: f64) -> bool {
        if self.core.path.path.update(now) {
            self.core.update_progress_data(now);
        }
        let progressed = self.core.progress.as_mut().is_some_and(|r| r.update(now));
        if !progressed && !self.has_render_change() {
            return false;
        }
        let (w, h) = self.size();
        self.core.frame.ensure(w, h);
        let text = self.core.text();
        let (px, ph) = (self.progress_x(), self.core.progress_frame().1);
        let py = if ph <= 0 { 0 } else { ((h - ph) / 2).max(0) };
        self.core.badge();
        let core = &mut self.core;
        if let Some(bitmap) = core.frame.bitmap.as_mut() {
            let mut c = Composer::new(bitmap);
            c.clear();
            if let Some(progress) = core.progress.as_ref().and_then(|r| r.frame().bitmap.as_ref()) {
                c.draw_layer(progress, px, py, Blend::Normal, 255, None);
            }
            if let Some((_, badge)) = core.badge.as_ref() {
                core.prebake.badge.draw(&mut c, badge, &text, 0, 0);
            }
        }
        self.core.signature = Some(self.signature());
        self.core.frame.update_id = self.core.frame.update_id.wrapping_add(1);
        true
    }
}

pub struct LevelDetails {
    core: LevelCore,
    numbers: NumberProgress,
    last_number_key: String,
}

fn details_progress_extra(extra: &FxExtra) -> FxExtra {
    ["color", "metallic"].iter().filter_map(|k| fx_extra(extra, k).map(|v| (k.to_string(), v.to_string()))).collect()
}

impl LevelDetails {
    pub fn new(ctx: &Context, now: f64) -> Result<Self, String> {
        let prebake = level_prebake(ctx, true)?;
        let config = prebake
            .progress_config
            .get_or_init(|| {
                let kind = RendererType::ClassicMiniProgress;
                Some(Rc::new(ConfigData::progress_bar(
                    kind,
                    ctx.config.width,
                    delegated_color(ctx.config.color),
                    details_progress_extra(&ctx.config.extra),
                    &ctx.config,
                    kind.id(),
                )))
            })
            .clone();
        let mut core = LevelCore {
            ctx: ctx.clone(),
            prebake,
            progress_config: config,
            progress: None,
            path: PathAnimator::default(),
            initialized: false,
            badge: None,
            frame: Frame::default(),
            signature: None,
        };
        if let Some(pctx) = core.progress_context() {
            core.progress = Some(Box::new(Renderer::of_class(RendererClass::ClassicMiniProgressBar, &pctx, now)?));
        }
        Ok(Self { core, numbers: NumberProgress::default(), last_number_key: String::new() })
    }

    fn details(&self) -> &Details {
        self.core.prebake.details.as_ref().expect("level details prebake")
    }

    fn progress_x(&self) -> i32 {
        DETAILS_BADGE_X + badge_width(self.core.digits()) + DETAILS_BAR_SPACING_X
    }

    fn progress_width(&self) -> i32 {
        let w = self.core.progress_frame().0;
        if w > 0 { w } else { classic_frame_width(self.core.ctx.config.width) }
    }

    fn size(&self) -> (i32, i32) {
        (self.progress_x() + self.progress_width() + DETAILS_FRAME_RIGHT_PADDING, DETAILS_FRAME_HEIGHT)
    }

    fn signature(&self) -> (i32, i32, i32, u32) {
        let (w, h) = self.size();
        (w, h, self.core.path.level(), self.core.frame_argb())
    }

    fn has_render_change(&self) -> bool {
        let (w, h) = self.size();
        self.core.frame.bitmap.is_none()
            || self.core.frame.width() != w
            || self.core.frame.height() != h
            || Some(self.signature()) != self.core.signature
    }

    fn number_plan(&self) -> Plan {
        let (current, max) = self.numbers.display(self.core.path.path());
        render_plan(&current, &max, self.progress_width())
    }

    fn has_final_number_change(&self) -> bool {
        self.numbers.is_at_target(self.core.path.path()) && self.number_plan().key != self.last_number_key
    }

    pub fn frame(&self) -> &Frame {
        &self.core.frame
    }

    pub fn is_continuous(&self) -> bool {
        self.core.progress.as_ref().is_some_and(|r| r.is_continuous())
    }

    pub fn update_data(&mut self, ctx: Context, now: f64) {
        let sample = self.core.update_path(&ctx, now);
        let value = ctx.max.min(ctx.status.value);
        if ctx.status.is_initialize {
            self.numbers.snap_to(ctx.max, sample, value);
        } else {
            self.numbers.set_target(ctx.max, sample, value, self.core.path.path());
        }
        self.core.ctx = ctx;
        self.core.update_progress_data(now);
    }

    pub fn needs_update(&self, now: f64) -> bool {
        self.core.path.path.needs_update(self.progress_width().max(1) as f64)
            || self.core.progress.as_ref().is_some_and(|r| r.needs_update(now))
            || self.has_render_change()
            || self.has_final_number_change()
    }

    pub fn update(&mut self, now: f64) -> bool {
        if self.core.path.path.update(now) {
            self.core.update_progress_data(now);
        }
        let progressed = self.core.progress.as_mut().is_some_and(|r| r.update(now));
        if !progressed && !self.has_render_change() && !self.has_final_number_change() {
            return false;
        }
        let (w, h) = self.size();
        self.core.frame.ensure(w, h);
        let digits = self.core.digits();
        let text = self.core.text();
        let background = self.details().background(digits, w);
        let plan = self.number_plan();
        let px = self.progress_x();
        let number_x = px + (self.progress_width() - plan.width) / 2;
        self.core.badge();
        let prebake = self.core.prebake.clone();
        let core = &mut self.core;
        if let Some(bitmap) = core.frame.bitmap.as_mut() {
            let mut c = Composer::new(bitmap);
            c.clear();
            c.draw_layer(&background, 0, 0, Blend::Normal, 255, None);
            if let Some(progress) = core.progress.as_ref().and_then(|r| r.frame().bitmap.as_ref()) {
                c.draw_layer(progress, px, DETAILS_BAR_Y, Blend::Normal, 255, None);
            }
            if let Some(details) = prebake.details.as_ref() {
                details.numbers.draw(&mut c, &plan, number_x, DETAILS_NUMBER_Y);
            }
            if let Some((_, badge)) = core.badge.as_ref() {
                prebake.badge.draw(&mut c, badge, &text, DETAILS_BADGE_X, DETAILS_BADGE_Y);
            }
        }
        self.last_number_key = plan.key;
        self.core.signature = Some(self.signature());
        self.core.frame.update_id = self.core.frame.update_id.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_display_splits_level_and_fraction() {
        let mut a = PathAnimator::default();
        a.snap_to(PathSample::new(3.0, 0.25, false, Some(10.0)), 0.0);
        assert_eq!((a.level(), a.progress()), (3, 0.25));
        a.set_target(PathSample::new(5.0, 0.0, false, None), 0.0);
        a.path.update(200.0);
        assert!(a.path() > 3.25 && a.path() < 5.0);
        let maxed = PathSample::new(4.0, 1.0, true, None);
        assert_eq!(maxed.path(), 4.0);
    }

    #[test]
    fn badge_grows_with_its_digits() {
        assert_eq!((badge_width(1), badge_width(2), badge_width(3)), (21, 27, 35));
    }

    #[test]
    fn number_plans_shrink_to_fit() {
        assert_eq!(render_plan("120", "500", 61).key, "full:120/500");
        let narrow = render_plan("12345", "99999", 20);
        assert!(narrow.key.starts_with("truncated:"));
        assert!(narrow.width <= 20);
        assert_eq!(measure("1/2"), 4 + 12 + 7 - 2);
    }

    #[test]
    fn number_progress_shows_ellipsis_between_levels() {
        let mut n = NumberProgress::default();
        n.snap_to(100.0, PathSample::new(1.0, 0.5, false, None), 50.0);
        n.set_target(200.0, PathSample::new(3.0, 0.5, false, None), 100.0, 1.5);
        assert_eq!(n.display(1.5).1, "100");
        assert_eq!(n.display(2.2).1, "...");
        assert_eq!(n.display(3.5), ("100".to_string(), "200".to_string()));
    }
}
