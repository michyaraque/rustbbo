use std::cell::OnceCell;
use std::rc::Rc;

use proto::messages::{FxExtra, VariableFxConfig};

use super::assets::FxAssets;
use super::bitmap::Bitmap;
use super::ids::{Category, ColorType, RendererType, Width};
use super::renderers::Prebake;

pub struct ConfigData {
    pub category: Option<Category>,
    pub renderer: Option<RendererType>,
    pub width: Width,
    pub color: ColorType,
    pub default_min: f64,
    pub default_max: f64,
    pub extra: FxExtra,
    pub category_id: i32,
    pub style_id: i32,
    pub renderer_id: i32,
    pub prebake: OnceCell<Prebake>,
}

impl ConfigData {
    pub fn from_message(c: &VariableFxConfig) -> Self {
        Self {
            category: Category::from_id(c.category_id),
            renderer: RendererType::from_id(c.renderer_id),
            width: Width::from_id(c.width_id),
            color: ColorType::from_id(c.color_id),
            default_min: c.default_min_value as f64,
            default_max: c.default_max_value as f64,
            extra: c.extra.clone(),
            category_id: c.category_id,
            style_id: c.style_id,
            renderer_id: c.renderer_id,
            prebake: OnceCell::new(),
        }
    }

    pub fn progress_bar(
        renderer: RendererType,
        width: Width,
        color: ColorType,
        extra: FxExtra,
        parent: &ConfigData,
        renderer_id: i32,
    ) -> Self {
        Self {
            category: Some(Category::ProgressBar),
            renderer: Some(renderer),
            width,
            color,
            default_min: 0.0,
            default_max: 1.0,
            extra,
            category_id: parent.category_id,
            style_id: parent.style_id,
            renderer_id,
            prebake: OnceCell::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusData {
    pub value: f64,
    pub override_range: Option<(f64, f64)>,
    pub extra: FxExtra,
    pub is_initialize: bool,
}

#[derive(Clone)]
pub struct Context {
    pub assets: Rc<FxAssets>,
    pub config: Rc<ConfigData>,
    pub status: StatusData,
    pub min: f64,
    pub max: f64,
    pub progress: f64,
}

pub fn progress_of(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || max == min {
        return 0.0;
    }
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

impl Context {
    pub fn new(assets: Rc<FxAssets>, config: Rc<ConfigData>, status: StatusData) -> Self {
        let (min, max) = match status.override_range {
            Some((lo, hi)) => (lo, hi),
            None => (config.default_min, config.default_max),
        };
        let progress = progress_of(status.value, min, max);
        Self { assets, config, status, min, max, progress }
    }

    pub fn synthetic(assets: Rc<FxAssets>, config: Rc<ConfigData>, progress: f64, extra: FxExtra) -> Self {
        let status = StatusData { value: progress, override_range: None, extra, is_initialize: true };
        Self { assets, config, status, min: 0.0, max: 1.0, progress }
    }

    pub fn layer(&self, name: &str, description: &str) -> Result<Rc<Bitmap>, String> {
        self.assets.bitmap(name).ok_or_else(|| format!("Missing Variable FX {description} layer '{name}'."))
    }
}

#[derive(Debug, Default)]
pub struct Frame {
    pub bitmap: Option<Bitmap>,
    pub update_id: u32,
}

impl Frame {
    pub fn width(&self) -> i32 {
        self.bitmap.as_ref().map_or(0, |b| b.width)
    }

    pub fn height(&self) -> i32 {
        self.bitmap.as_ref().map_or(0, |b| b.height)
    }

    pub fn ensure(&mut self, width: i32, height: i32) -> bool {
        if self.bitmap.as_ref().is_some_and(|b| b.width == width && b.height == height) {
            return false;
        }
        self.bitmap = Some(Bitmap::new(width, height));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_clamps_and_guards_empty_ranges() {
        assert_eq!(progress_of(5.0, 0.0, 10.0), 0.5);
        assert_eq!(progress_of(15.0, 0.0, 10.0), 1.0);
        assert_eq!(progress_of(5.0, 3.0, 3.0), 0.0);
    }
}
