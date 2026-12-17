use std::cell::RefCell;
use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::fx_extra;

use super::super::bitmap::{Bitmap, Blend};
use super::super::color::{js_int, paint_color, parse_color, target_paint_color};
use super::super::composer::{Composer, rgb_transform};
use super::super::ids::ColorType;
use super::super::layout::{ConfiguredIcon, IconAlignment, IconOverlayLayout, OverlayInput};
use super::super::model::{Context, Frame};
use super::{Prebake, prebake};

const DESCRIPTION: &str = "number display";
const DEFAULT_COLOR_ROW: ColorType = ColorType::Green;

#[derive(Debug, Clone, Copy)]
struct Digit {
    value: char,
    source_x: i32,
    width: i32,
}

const fn digit(value: char, source_x: i32, width: i32) -> Digit {
    Digit { value, source_x, width }
}

struct Design {
    name: &'static str,
    digit_height: i32,
    digit_spacing: i32,
    icon_overlap: i32,
    digits: [Digit; 11],
}

const BLOCKY: Design = Design {
    name: "blocky",
    digit_height: 22,
    digit_spacing: 3,
    icon_overlap: -6,
    digits: [
        digit('0', 0, 13),
        digit('1', 14, 9),
        digit('2', 24, 13),
        digit('3', 38, 13),
        digit('4', 52, 13),
        digit('5', 66, 13),
        digit('6', 80, 13),
        digit('7', 94, 13),
        digit('8', 108, 13),
        digit('9', 122, 13),
        digit('-', 136, 13),
    ],
};

const SHALIMAR: Design = Design {
    name: "shalimar",
    digit_height: 23,
    digit_spacing: 3,
    icon_overlap: -6,
    digits: [
        digit('0', 0, 17),
        digit('1', 18, 17),
        digit('2', 36, 17),
        digit('3', 54, 17),
        digit('4', 72, 17),
        digit('5', 90, 17),
        digit('6', 108, 17),
        digit('7', 126, 17),
        digit('8', 144, 17),
        digit('9', 162, 17),
        digit('-', 180, 17),
    ],
};

const FREEZE_STYLE: Design = Design {
    name: "freeze_style",
    digit_height: 21,
    digit_spacing: -4,
    icon_overlap: -1,
    digits: [
        digit('0', 0, 16),
        digit('1', 17, 13),
        digit('2', 31, 16),
        digit('3', 48, 16),
        digit('4', 65, 16),
        digit('5', 82, 16),
        digit('6', 99, 16),
        digit('7', 116, 16),
        digit('8', 133, 16),
        digit('9', 150, 16),
        digit('-', 167, 16),
    ],
};

const FREEZE_COLOR_ROWS: [(ColorType, i32); 5] =
    [(ColorType::Red, 0), (ColorType::Green, 22), (ColorType::Blue, 44), (ColorType::Yellow, 66), (ColorType::White, 88)];

fn recolorable_design(name: Option<&str>) -> Option<&'static Design> {
    match name {
        Some("blocky") => Some(&BLOCKY),
        Some("shalimar") => Some(&SHALIMAR),
        _ => None,
    }
}

struct Layers {
    numbers: Rc<Bitmap>,
    number_lines: Option<Rc<Bitmap>>,
    darkening: Option<Rc<Bitmap>>,
    lighting: Option<Rc<Bitmap>>,
}

pub struct NumberPrebake {
    layers: Layers,
    by_rgb: RefCell<AHashMap<u32, Rc<Bitmap>>>,
}

impl NumberPrebake {
    fn create(ctx: &Context, design: &Design) -> Result<Self, String> {
        let name = |part: &str| format!("variablefx_number_{}_{part}", design.name);
        let required = |part: &str| ctx.layer(&name(part), DESCRIPTION);
        let layers = Layers {
            numbers: required("numbers")?,
            number_lines: if design.name == "shalimar" { Some(required("number_lines")?) } else { None },
            darkening: Some(required("darkening")?),
            lighting: Some(required("lighting")?),
        };
        Ok(Self { layers, by_rgb: RefCell::new(AHashMap::new()) })
    }

    fn numbers(&self, rgb: u32) -> Rc<Bitmap> {
        let rgb = rgb & 0xFF_FFFF;
        self.by_rgb
            .borrow_mut()
            .entry(rgb)
            .or_insert_with(|| {
                let l = &self.layers;
                let mut out = Bitmap::new(l.numbers.width, l.numbers.height);
                let mut c = Composer::new(&mut out);
                c.clear();
                c.draw_source_region(
                    &l.numbers,
                    0,
                    0,
                    l.numbers.width,
                    l.numbers.height,
                    0,
                    0,
                    Blend::Normal,
                    255,
                    None,
                    Some(rgb_transform(rgb)),
                );
                for (layer, blend) in [(&l.number_lines, Blend::Normal), (&l.darkening, Blend::Multiply), (&l.lighting, Blend::Add)] {
                    if let Some(layer) = layer {
                        c.draw_layer(layer, 0, 0, blend, 255, None);
                    }
                }
                Rc::new(out)
            })
            .clone()
    }
}

enum Source {
    Recolorable { prebake: Rc<NumberPrebake>, rgb: u32, rendered: Option<u32> },
    Baked { numbers: Rc<Bitmap>, source_y: i32, dynamic: bool, rendered: Option<i32> },
}

pub struct NumberDisplay {
    design: &'static Design,
    source: Source,
    icon: Option<ConfiguredIcon>,
    alignment: IconAlignment,
    value: String,
    rendered: Option<String>,
    frame: Frame,
}

fn display_value(value: f64) -> String {
    if value.is_finite() { js_int(value).to_string() } else { "0".to_string() }
}

fn recolor_rgb(ctx: &Context) -> u32 {
    if ctx.config.color == ColorType::DynamicTeamColor {
        target_paint_color(ctx.config.color, &ctx.config.extra, 0.0, &ctx.status.extra).rgb
    } else {
        paint_color(ctx.config.color, &ctx.config.extra).rgb
    }
}

fn baked_source_y(ctx: &Context) -> i32 {
    let mut row = ctx.config.color;
    if row == ColorType::DynamicTeamColor {
        let delegated = parse_color(fx_extra(&ctx.status.extra, "delegated_color"));
        row =
            FREEZE_COLOR_ROWS.iter().map(|&(c, _)| c).find(|c| Some(c.rgb()) == delegated).unwrap_or(
                if FREEZE_COLOR_ROWS.iter().any(|&(c, _)| c == ColorType::White) { ColorType::White } else { DEFAULT_COLOR_ROW },
            );
    }
    FREEZE_COLOR_ROWS
        .iter()
        .find(|&&(c, _)| c == row)
        .or_else(|| FREEZE_COLOR_ROWS.iter().find(|&&(c, _)| c == DEFAULT_COLOR_ROW))
        .map_or(0, |&(_, y)| y)
}

impl NumberDisplay {
    pub fn recolorable(ctx: &Context) -> Result<Self, String> {
        let name = fx_extra(&ctx.config.extra, "design");
        let design = recolorable_design(name)
            .ok_or_else(|| format!("Unknown recolorable Variable FX number display design '{}'.", name.unwrap_or("")))?;
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Number(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Number(Rc::new(NumberPrebake::create(ctx, design)?))),
        )?;
        Self::with(ctx, design, Source::Recolorable { prebake, rgb: recolor_rgb(ctx), rendered: None })
    }

    pub fn baked(ctx: &Context) -> Result<Self, String> {
        let name = fx_extra(&ctx.config.extra, "design");
        if name != Some(FREEZE_STYLE.name) {
            return Err(format!("Unknown baked-color Variable FX number display design '{}'.", name.unwrap_or("")));
        }
        let numbers = ctx.layer(&format!("variablefx_number_{}_numbers", FREEZE_STYLE.name), DESCRIPTION)?;
        let source = Source::Baked {
            numbers,
            source_y: baked_source_y(ctx),
            dynamic: ctx.config.color == ColorType::DynamicTeamColor,
            rendered: None,
        };
        Self::with(ctx, &FREEZE_STYLE, source)
    }

    fn with(ctx: &Context, design: &'static Design, source: Source) -> Result<Self, String> {
        Ok(Self {
            design,
            source,
            icon: ConfiguredIcon::resolve(&ctx.assets, &ctx.config.extra)?,
            alignment: IconAlignment::resolve(&ctx.config.extra),
            value: display_value(ctx.status.value),
            rendered: None,
            frame: Frame::default(),
        })
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn is_continuous(&self) -> bool {
        false
    }

    pub fn update_data(&mut self, ctx: Context, _now: f64) {
        self.value = display_value(ctx.status.value);
        match &mut self.source {
            Source::Recolorable { rgb, .. } => *rgb = recolor_rgb(&ctx),
            Source::Baked { source_y, dynamic: true, .. } => *source_y = baked_source_y(&ctx),
            Source::Baked { .. } => {}
        }
    }

    fn source_changed(&self) -> bool {
        match &self.source {
            Source::Recolorable { rgb, rendered, .. } => *rendered != Some(*rgb),
            Source::Baked { source_y, rendered, .. } => *rendered != Some(*source_y),
        }
    }

    pub fn needs_update(&self, _now: f64) -> bool {
        self.frame.bitmap.is_none() || self.rendered.as_deref() != Some(self.value.as_str()) || self.source_changed()
    }

    fn digits(&self) -> Result<Vec<Digit>, String> {
        self.value
            .chars()
            .map(|ch| {
                self.design
                    .digits
                    .iter()
                    .copied()
                    .find(|d| d.value == ch)
                    .ok_or_else(|| format!("Missing Variable FX number display digit '{ch}'."))
            })
            .collect()
    }

    fn layout(&self, digits: &[Digit]) -> IconOverlayLayout {
        let width = digits.iter().map(|d| d.width).sum::<i32>() + self.design.digit_spacing * (digits.len() as i32 - 1).max(0);
        IconOverlayLayout::resolve(OverlayInput {
            alignment: self.alignment,
            content_width: width.max(0),
            content_height: self.design.digit_height,
            content_y_offset: 0,
            icon_width: self.icon.as_ref().map_or(0, |i| i.bitmap.width),
            icon_height: self.icon.as_ref().map_or(0, |i| i.bitmap.height),
            icon_offset_x: 0,
            icon_offset_y: 0,
            overlap: self.design.icon_overlap,
        })
    }

    pub fn update(&mut self, now: f64) -> bool {
        if !self.needs_update(now) {
            return false;
        }
        let digits = match self.digits() {
            Ok(d) => d,
            Err(e) => {
                log::warn!("{e}");
                self.rendered = Some(self.value.clone());
                return false;
            }
        };
        let layout = self.layout(&digits);
        if self.frame.ensure(layout.frame_width, layout.frame_height) {
            self.rendered = None;
        }
        let (source, sy) = match &self.source {
            Source::Recolorable { prebake, rgb, .. } => (prebake.numbers(*rgb), 0),
            Source::Baked { numbers, source_y, .. } => (numbers.clone(), *source_y),
        };
        let height = self.design.digit_height;
        let spacing = self.design.digit_spacing;
        if let Some(bitmap) = self.frame.bitmap.as_mut() {
            let mut c = Composer::new(bitmap);
            c.clear();
            let mut x = layout.content_x;
            for d in &digits {
                c.draw_source_region(&source, d.source_x, sy, d.width, height, x, layout.content_y, Blend::Normal, 255, None, None);
                x += d.width + spacing;
            }
            if let Some(icon) = &self.icon {
                for at in &layout.placements {
                    c.draw_layer(&icon.bitmap, at.x, at.y, Blend::Normal, 255, None);
                }
            }
        }
        self.rendered = Some(self.value.clone());
        match &mut self.source {
            Source::Recolorable { rgb, rendered, .. } => *rendered = Some(*rgb),
            Source::Baked { source_y, rendered, .. } => *rendered = Some(*source_y),
        }
        self.frame.update_id = self.frame.update_id.wrapping_add(1);
        true
    }
}
