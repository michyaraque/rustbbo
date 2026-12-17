mod arrow;
mod bar;
mod block;
mod classic;
mod heart;
mod level;
mod number;
mod stacked;
mod striped;
#[cfg(test)]
mod tests;
mod thermometer;

use std::rc::Rc;

use proto::messages::fx_extra;

use super::ids::{RendererClass, Width, resolve_class};
use super::model::{ConfigData, Context, Frame};

pub use self::bar::Bar;

#[derive(Clone)]
pub enum Prebake {
    Classic(Rc<classic::ClassicPrebake>),
    Block(Rc<block::BlockPrebake>),
    Striped(Rc<striped::StripedPrebake>),
    Arrow(Rc<arrow::ArrowPrebake>),
    Heart(Rc<heart::HeartPrebake>),
    Thermometer(Rc<thermometer::ThermometerPrebake>),
    Stacked(Rc<stacked::StackedPrebake>),
    Number(Rc<number::NumberPrebake>),
    Level(Rc<level::LevelPrebake>),
}

pub fn prebake<T>(
    config: &ConfigData,
    pick: impl Fn(&Prebake) -> Option<Rc<T>>,
    create: impl FnOnce() -> Result<Prebake, String>,
) -> Result<Rc<T>, String> {
    if config.prebake.get().is_none() {
        let _ = config.prebake.set(create()?);
    }
    config.prebake.get().and_then(pick).ok_or_else(|| "Variable FX prebake belongs to another renderer.".to_string())
}

pub fn segment_count(width: Width, extra: &super::color::Extra, default: fn(Width) -> i32) -> i32 {
    let override_count = fx_extra(extra, "segments")
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(super::color::js_int)
        .filter(|&n| n > 0)
        .map(|n| n.min(100));
    override_count.unwrap_or_else(|| default(width))
}

pub enum Renderer {
    Classic(Bar<classic::Classic>),
    Block(Bar<block::Block>),
    Striped(Bar<striped::Striped>),
    Arrow(Bar<arrow::Arrow>),
    Heart(Bar<heart::Heart>),
    Thermometer(Bar<thermometer::Thermometer>),
    Stacked(stacked::Stacked),
    Number(number::NumberDisplay),
    LevelWithProgress(Box<level::LevelWithProgress>),
    LevelDetails(Box<level::LevelDetails>),
}

macro_rules! each {
    ($self:expr, $r:ident => $body:expr) => {
        match $self {
            Renderer::Classic($r) => $body,
            Renderer::Block($r) => $body,
            Renderer::Striped($r) => $body,
            Renderer::Arrow($r) => $body,
            Renderer::Heart($r) => $body,
            Renderer::Thermometer($r) => $body,
            Renderer::Stacked($r) => $body,
            Renderer::Number($r) => $body,
            Renderer::LevelWithProgress($r) => $body,
            Renderer::LevelDetails($r) => $body,
        }
    };
}

impl Renderer {
    pub fn create(ctx: &Context, now: f64) -> Result<Self, String> {
        let config = &ctx.config;
        let class = resolve_class(&ctx.assets.mappings, config.renderer_id, config.category, config.renderer)
            .ok_or_else(|| format!("No Variable FX renderer registered for renderer id '{}'.", config.renderer_id))?;
        Self::of_class(class, ctx, now)
    }

    pub fn of_class(class: RendererClass, ctx: &Context, now: f64) -> Result<Self, String> {
        let mut renderer = match class {
            RendererClass::ClassicProgressBar => Self::Classic(Bar::new(classic::Classic::new(ctx, classic::Spec::CLASSIC)?, ctx.clone())),
            RendererClass::ClassicMiniProgressBar => {
                Self::Classic(Bar::new(classic::Classic::new(ctx, classic::Spec::CLASSIC_MINI)?, ctx.clone()))
            }
            RendererClass::HealthProgressBar => Self::Classic(Bar::new(classic::Classic::new(ctx, classic::Spec::HEALTH)?, ctx.clone())),
            RendererClass::BossHealthBar => Self::Classic(Bar::new(classic::Classic::new(ctx, classic::Spec::BOSS)?, ctx.clone())),
            RendererClass::BlockProgressBar => Self::Block(Bar::new(block::Block::new(ctx)?, ctx.clone())),
            RendererClass::StripedProgressBar => Self::Striped(Bar::new(striped::Striped::new(ctx)?, ctx.clone())),
            RendererClass::ArrowProgressBar => Self::Arrow(Bar::new(arrow::Arrow::new(ctx)?, ctx.clone())),
            RendererClass::MaskedHeartFill => Self::Heart(Bar::new(heart::Heart::new(ctx)?, ctx.clone())),
            RendererClass::ThermometerHealthPoints => Self::Thermometer(Bar::new(thermometer::Thermometer::new(ctx)?, ctx.clone())),
            RendererClass::StackedHealthPoints => Self::Stacked(stacked::Stacked::new(ctx)?),
            RendererClass::RecolorableNumberDisplay => Self::Number(number::NumberDisplay::recolorable(ctx)?),
            RendererClass::BakedColorNumberDisplay => Self::Number(number::NumberDisplay::baked(ctx)?),
            RendererClass::LevelWithProgress => Self::LevelWithProgress(Box::new(level::LevelWithProgress::new(ctx, now)?)),
            RendererClass::LevelDetails => Self::LevelDetails(Box::new(level::LevelDetails::new(ctx, now)?)),
        };
        renderer.update_data(ctx.clone(), now);
        Ok(renderer)
    }

    pub fn frame(&self) -> &Frame {
        each!(self, r => r.frame())
    }

    pub fn is_continuous(&self) -> bool {
        each!(self, r => r.is_continuous())
    }

    pub fn update_data(&mut self, ctx: Context, now: f64) {
        each!(self, r => r.update_data(ctx, now))
    }

    pub fn needs_update(&self, now: f64) -> bool {
        each!(self, r => r.needs_update(now))
    }

    pub fn update(&mut self, now: f64) -> bool {
        each!(self, r => r.update(now))
    }
}
