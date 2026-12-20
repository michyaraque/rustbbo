use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::{FxExtra, fx_extra};

use super::super::animation::{AnimatedScalar, Dynamics};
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

mod badge;
mod glyphs;
mod number;
mod path;

use self::badge::*;
use self::glyphs::*;
use self::number::*;
use self::path::*;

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
mod tests;
