use std::rc::Rc;

use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::composer::Composer;
use super::super::ids::Width;
use super::super::model::Context;
use super::bar::{BarKind, BarView};
use super::classic::BarLayout;
use super::{Prebake, prebake, segment_count};

const DESCRIPTION: &str = "thermometer health points";
const FRAME_SLICE_WIDTH: i32 = 3;
const DARKENING_SLICE_WIDTH: i32 = 4;
const FILL_X: i32 = 2;
const FILL_Y: i32 = 2;
const LIGHTING_INSET_X: i32 = 3;
const LIGHTING_Y: i32 = FILL_Y + 1;
const LIGHTING_SOURCE_X: i32 = LIGHTING_INSET_X;
const LIGHTING_SOURCE_Y: i32 = LIGHTING_Y - FILL_Y;
const LIGHTING_SOURCE_WIDTH: i32 = 1;
const LIGHTING_SOURCE_HEIGHT: i32 = 1;
const SEGMENT_WIDTH: i32 = 5;
const SPLITTER_WIDTH: i32 = 2;
const SPLITTER_SOURCE_X: i32 = 0;
const SPLITTER_SOURCE_Y: i32 = FILL_Y;

fn default_segments(w: Width) -> i32 {
    match w {
        Width::ExtraSmall => 4,
        Width::Small => 6,
        Width::Large => 12,
        Width::ExtraLarge => 15,
        _ => 9,
    }
}

pub struct ThermometerPrebake {
    background: Bitmap,
    bar: Bitmap,
    darkening: Bitmap,
    splitters: Bitmap,
    layout: BarLayout,
}

fn pixel(c: &mut Composer, src: &Bitmap, sx: i32, sy: i32, dx: i32, dy: i32) {
    c.draw_tiled_chunk(src, Rect::new(sx, sy, 1, 1), dx, dy, 1, 1, Blend::Normal, 255, None);
}

impl ThermometerPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let config = &ctx.config;
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let background = layer("variablefx_thermometer_health_points_background")?;
        let darkening = layer("variablefx_thermometer_health_points_darkening")?;
        let fill = layer("variablefx_thermometer_health_points_fill")?;
        let lighting = layer("variablefx_thermometer_health_points_lighting")?;
        let splitters = layer("variablefx_thermometer_health_points_splitters")?;
        let top = layer("variablefx_thermometer_health_points_top")?;
        let width = segment_count(config.width, &config.extra, default_segments) * SEGMENT_WIDTH + FILL_X * 2 + 1;
        let l = BarLayout {
            fill_height: (background.height - FILL_Y * 2).max(1),
            fill_width: (width - FILL_X * 2).max(0),
            fill_x: FILL_X,
            fill_y: FILL_Y,
            height: background.height,
            slice_left: FRAME_SLICE_WIDTH,
            slice_right: FRAME_SLICE_WIDTH,
            width,
        };
        let blank = || Bitmap::new(l.width, l.height);
        let mut bg = blank();
        {
            let mut c = Composer::new(&mut bg);
            c.clear();
            c.draw_three_slice(
                &background,
                l.background_slice_left(),
                l.background_slice_right(),
                l.width,
                0,
                0,
                Blend::Normal,
                255,
                None,
                None,
            );
        }
        let mut bar = blank();
        {
            let mut c = Composer::new(&mut bar);
            c.clear();
            if l.fill_width > 0 && fill.width > 0 && fill.height > 0 {
                c.draw_tiled_chunk(&fill, Rect::new(0, 0, 1, 1), l.fill_x, l.fill_y, l.fill_width, l.fill_height, Blend::Normal, 255, None);
            }
            let s = (l.fill_width - LIGHTING_INSET_X).min(l.fill_width - LIGHTING_INSET_X * 2);
            if s > 0
                && lighting.width >= LIGHTING_SOURCE_X + LIGHTING_SOURCE_WIDTH
                && lighting.height >= LIGHTING_SOURCE_Y + LIGHTING_SOURCE_HEIGHT
            {
                c.draw_tiled_chunk(
                    &lighting,
                    Rect::new(LIGHTING_SOURCE_X, LIGHTING_SOURCE_Y, LIGHTING_SOURCE_WIDTH, LIGHTING_SOURCE_HEIGHT),
                    l.fill_x + LIGHTING_INSET_X,
                    LIGHTING_Y,
                    s,
                    1,
                    Blend::Add,
                    255,
                    None,
                );
            }
        }
        let mut dark = blank();
        {
            let mut c = Composer::new(&mut dark);
            c.clear();
            c.draw_three_slice(
                &darkening,
                DARKENING_SLICE_WIDTH,
                DARKENING_SLICE_WIDTH,
                l.fill_width,
                l.fill_x,
                l.fill_y,
                Blend::Normal,
                255,
                None,
                None,
            );
        }
        let mut split = blank();
        {
            let mut c = Composer::new(&mut split);
            c.clear();
            let (a, s) = (FILL_X.min(top.width - 1), (top.width - FILL_X - 1).max(0));
            let (o, d) = (FILL_Y.min(top.height - 1), (top.height - FILL_Y - 1).max(0));
            let (left, right) = (l.fill_x, l.width - l.fill_x - 1);
            let (upper, lower) = (l.fill_y, l.fill_y + l.fill_height - 1);
            pixel(&mut c, &top, a, o, left, upper);
            pixel(&mut c, &top, a, d, left, lower);
            pixel(&mut c, &top, s, o, right, upper);
            pixel(&mut c, &top, s, d, right, lower);
            let h = l.fill_height.min(splitters.height - SPLITTER_SOURCE_Y);
            let w = SPLITTER_WIDTH.min(splitters.width - SPLITTER_SOURCE_X);
            let clip = Some(Rect::new(l.fill_x, l.fill_y, l.fill_width, l.fill_height));
            if w > 0 && h > 0 {
                let mut at = SEGMENT_WIDTH;
                while at < l.fill_width - SEGMENT_WIDTH {
                    c.draw_tiled_chunk(
                        &splitters,
                        Rect::new(SPLITTER_SOURCE_X, SPLITTER_SOURCE_Y, w, h),
                        l.fill_x + at,
                        l.fill_y,
                        w,
                        l.fill_height,
                        Blend::Normal,
                        255,
                        clip,
                    );
                    at += SEGMENT_WIDTH;
                }
            }
        }
        Ok(Self { background: bg, bar, darkening: dark, splitters: split, layout: l })
    }
}

pub struct Thermometer {
    prebake: Rc<ThermometerPrebake>,
}

impl Thermometer {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Thermometer(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Thermometer(Rc::new(ThermometerPrebake::create(ctx)?))),
        )?;
        Ok(Self { prebake })
    }
}

impl BarKind for Thermometer {
    fn frame_size(&self) -> (i32, i32) {
        (self.prebake.layout.width, self.prebake.layout.height)
    }

    fn progress_pixel_width(&self) -> i32 {
        self.prebake.layout.fill_width
    }

    fn render(&mut self, target: &mut Bitmap, view: BarView) {
        let p = &self.prebake;
        let l = &p.layout;
        let mut c = Composer::new(target);
        c.draw_layer(&p.background, 0, 0, Blend::Normal, 255, None);
        if view.filled > 0 {
            c.draw_layer(&p.bar, 0, 0, Blend::Normal, 255, Some(Rect::new(l.fill_x, l.fill_y, view.filled, l.fill_height)));
        }
        c.draw_layer(&p.darkening, 0, 0, Blend::Multiply, 255, None);
        c.draw_layer(&p.splitters, 0, 0, Blend::Normal, 255, None);
    }
}
