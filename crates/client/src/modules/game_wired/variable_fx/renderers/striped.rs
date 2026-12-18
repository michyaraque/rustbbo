use std::rc::Rc;

use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::color::{paint_color, scale_value_in_hsv};
use super::super::composer::Composer;
use super::super::ids::Width;
use super::super::layout::{BAR_ICON_CONTENT_Y_OFFSET_PX, ConfiguredIcon, IconAlignment, IconOverlayLayout};
use super::super::model::Context;
use super::bar::{BarKind, BarView};
use super::classic::{BarLayout, draw_background};
use super::{Prebake, prebake};

const DESCRIPTION: &str = "striped progress bar";
const FRAME_HEIGHT: i32 = 13;
const FRAME_SIDE_WIDTH: i32 = 3;
const FILL_Y: i32 = 3;
const FILL_HEIGHT: i32 = 7;
const OVERLAY_SLICE_WIDTH: i32 = 3;
const LIGHTING_SLICE_LEFT_WIDTH: i32 = 9;
const BAR_END_WIDTH: i32 = 2;
const BAR_END_MINIMUM_FILL_WIDTH: i32 = 4;
const STRIPE_PERIOD_PX: i32 = 10;
const STRIPE_STEP_MS: f64 = 70.0;
const STRIPE_VALUE_SCALE: f64 = 0.5;

fn frame_width(w: Width) -> i32 {
    match w {
        Width::ExtraSmall => 29,
        Width::Small => 37,
        Width::Large => 69,
        Width::ExtraLarge => 85,
        _ => 53,
    }
}

fn stripe_rgb(rgb: u32) -> u32 {
    scale_value_in_hsv(rgb, STRIPE_VALUE_SCALE)
}

fn stripe_phase(now: f64) -> i32 {
    if now <= 0.0 { 0 } else { ((now / STRIPE_STEP_MS) as i64 % STRIPE_PERIOD_PX as i64) as i32 }
}

struct Overlay {
    blend: Blend,
    layer: Rc<Bitmap>,
    slice_left: i32,
    slice_right: i32,
}

pub struct StripedPrebake {
    metallic: Option<Rc<Bitmap>>,
    overlays: Vec<Overlay>,
    background: Bitmap,
    bar_shape: Bitmap,
    foreground: Option<Bitmap>,
    stripes_shape: Bitmap,
    bar: Option<(Bitmap, Bitmap)>,
    stripes: Option<Bitmap>,
    icon_layout: IconOverlayLayout,
    layout: BarLayout,
}

fn tinted(target: &mut Bitmap, shape: &Bitmap, argb: u32) {
    let mut c = Composer::new(target);
    c.clear();
    c.draw_tinted_layer(shape, 0, 0, argb, Blend::Normal, 255, None);
}

impl StripedPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let config = &ctx.config;
        let paint = paint_color(config.color, &config.extra);
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let m = paint.metallic;
        let background = layer("variablefx_striped_bar_background")?;
        let bar = layer("variablefx_striped_bar_fill")?;
        let darkening = layer(if m { "variablefx_striped_bar_darkening_metallic" } else { "variablefx_striped_bar_darkening" })?;
        let lighting = layer(if m { "variablefx_striped_bar_lighting_metallic" } else { "variablefx_striped_bar_lighting" })?;
        let metallic = if m { Some(layer("variablefx_striped_bar_metallic")?) } else { None };
        let stripe = layer("variablefx_striped_bar_stripe")?;
        let width = frame_width(config.width);
        let layout = BarLayout {
            fill_height: FILL_HEIGHT,
            fill_width: (width - FRAME_SIDE_WIDTH * 2).max(0),
            fill_x: FRAME_SIDE_WIDTH,
            fill_y: FILL_Y,
            height: FRAME_HEIGHT,
            slice_left: FRAME_SIDE_WIDTH,
            slice_right: FRAME_SIDE_WIDTH,
            width,
        };
        let icon = ConfiguredIcon::resolve(&ctx.assets, &config.extra)?;
        let alignment = IconAlignment::resolve(&config.extra);
        let icon_layout = IconOverlayLayout::for_bar(layout.width, layout.height, icon.as_ref(), alignment, BAR_ICON_CONTENT_Y_OFFSET_PX);
        let overlays = vec![
            Overlay { blend: Blend::Multiply, layer: darkening, slice_left: OVERLAY_SLICE_WIDTH, slice_right: OVERLAY_SLICE_WIDTH },
            Overlay { blend: Blend::Add, layer: lighting, slice_left: LIGHTING_SLICE_LEFT_WIDTH, slice_right: OVERLAY_SLICE_WIDTH },
        ];
        let (fw, fh) = (icon_layout.frame_width, icon_layout.frame_height);
        let (cx, cy) = (icon_layout.content_x, icon_layout.content_y);
        let mut background_prebake = Bitmap::new(fw, fh);
        draw_background(&mut background_prebake, &background, &layout, &icon_layout);
        let mut bar_shape = Bitmap::new(fw, fh);
        {
            let mut c = Composer::new(&mut bar_shape);
            c.clear();
            c.draw_three_slice(
                &bar,
                layout.slice_left,
                layout.slice_right,
                layout.fill_width,
                cx + layout.fill_x,
                cy + layout.fill_y,
                Blend::Normal,
                255,
                None,
                None,
            );
        }
        let foreground = match (&icon, icon_layout.has_icon) {
            (Some(icon), true) => {
                let mut fg = Bitmap::new(fw, fh);
                let mut c = Composer::new(&mut fg);
                c.clear();
                c.draw_layer(&icon.bitmap, icon_layout.icon_x, icon_layout.icon_y, Blend::Normal, 255, None);
                Some(fg)
            }
            (None, true) => Some(Bitmap::new(fw, fh)),
            _ => None,
        };
        let mut stripes_shape = Bitmap::new(fw + STRIPE_PERIOD_PX + stripe.width, fh);
        {
            let mut c = Composer::new(&mut stripes_shape);
            c.clear();
            let mut o = 0;
            while o <= layout.fill_width + STRIPE_PERIOD_PX {
                c.draw_layer(&stripe, cx + layout.fill_x + o, cy + layout.fill_y, Blend::Normal, 255, None);
                o += STRIPE_PERIOD_PX;
            }
        }
        let mut prebake = Self {
            metallic,
            overlays,
            background: background_prebake,
            bar_shape,
            foreground,
            stripes_shape,
            bar: None,
            stripes: None,
            icon_layout,
            layout,
        };
        if !config.color.is_dynamic() {
            let mut bar = Bitmap::new(fw, fh);
            let mut end = Bitmap::new(BAR_END_WIDTH, fh);
            prebake.draw_bar(&mut bar, &mut end, 0xFF00_0000 | paint.rgb);
            let mut stripes = Bitmap::new(prebake.stripes_shape.width, prebake.stripes_shape.height);
            tinted(&mut stripes, &prebake.stripes_shape, 0xFF00_0000 | stripe_rgb(paint.rgb));
            prebake.bar = Some((bar, end));
            prebake.stripes = Some(stripes);
        }
        Ok(prebake)
    }

    fn fill_clip(&self, width: i32) -> Rect {
        let (l, i) = (&self.layout, &self.icon_layout);
        Rect::new(i.content_x + l.fill_x, i.content_y + l.fill_y, width, l.fill_height)
    }

    fn draw_bar(&self, bar: &mut Bitmap, end: &mut Bitmap, argb: u32) {
        let (l, i) = (&self.layout, &self.icon_layout);
        {
            let mut c = Composer::new(bar);
            c.clear();
            c.draw_tinted_layer(&self.bar_shape, 0, 0, argb, Blend::Normal, 255, None);
            let (x, y) = (i.content_x + l.fill_x, i.content_y + l.fill_y);
            if let Some(metallic) = &self.metallic {
                c.draw_repeated_three_slice(
                    metallic,
                    LIGHTING_SLICE_LEFT_WIDTH,
                    OVERLAY_SLICE_WIDTH,
                    l.fill_width,
                    x,
                    y,
                    Blend::Add,
                    255,
                    None,
                );
            }
            for o in &self.overlays {
                c.draw_repeated_three_slice(&o.layer, o.slice_left, o.slice_right, l.fill_width, x, y, o.blend, 255, None);
            }
        }
        let mut c = Composer::new(end);
        c.clear();
        c.draw_layer(bar, -(i.content_x + l.fill_x + l.fill_width - BAR_END_WIDTH), 0, Blend::Normal, 255, None);
    }
}

pub struct Striped {
    prebake: Rc<StripedPrebake>,
    bar_cache: Option<(Bitmap, Bitmap)>,
    bar_argb: Option<u32>,
    stripes_cache: Option<Bitmap>,
    stripes_argb: Option<u32>,
    last_phase: i32,
}

impl Striped {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Striped(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Striped(Rc::new(StripedPrebake::create(ctx)?))),
        )?;
        let (fw, fh) = (prebake.icon_layout.frame_width, prebake.icon_layout.frame_height);
        let bar_cache = prebake.bar.is_none().then(|| (Bitmap::new(fw, fh), Bitmap::new(BAR_END_WIDTH, fh)));
        let stripes_cache = prebake.stripes.is_none().then(|| Bitmap::new(prebake.stripes_shape.width, prebake.stripes_shape.height));
        Ok(Self { prebake, bar_cache, bar_argb: None, stripes_cache, stripes_argb: None, last_phase: -1 })
    }
}

impl BarKind for Striped {
    fn frame_size(&self) -> (i32, i32) {
        (self.prebake.icon_layout.frame_width, self.prebake.icon_layout.frame_height)
    }

    fn progress_pixel_width(&self) -> i32 {
        self.prebake.layout.fill_width
    }

    fn is_continuous(&self, filled: i32) -> bool {
        filled > 0
    }

    fn has_specific_change(&self, filled: i32, now: f64) -> bool {
        filled > 0 && stripe_phase(now) != self.last_phase
    }

    fn did_render(&mut self, now: f64) {
        self.last_phase = stripe_phase(now);
    }

    fn render(&mut self, target: &mut Bitmap, view: BarView) {
        let p = self.prebake.clone();
        let mut c = Composer::new(target);
        c.draw_layer(&p.background, 0, 0, Blend::Normal, 255, None);
        let a = view.filled;
        if a > 0 {
            if let Some((bar, end)) = self.bar_cache.as_mut()
                && self.bar_argb != Some(view.fill_argb)
            {
                self.bar_argb = Some(view.fill_argb);
                p.draw_bar(bar, end, view.fill_argb);
            }
            let stripe_argb = 0xFF00_0000 | stripe_rgb(view.fill_argb & 0xFF_FFFF);
            if let Some(stripes) = self.stripes_cache.as_mut()
                && self.stripes_argb != Some(stripe_argb)
            {
                self.stripes_argb = Some(stripe_argb);
                tinted(stripes, &p.stripes_shape, stripe_argb);
            }
            let (Some((bar, end)), Some(stripes)) =
                (p.bar.as_ref().or(self.bar_cache.as_ref()), p.stripes.as_ref().or(self.stripes_cache.as_ref()))
            else {
                return;
            };
            let clip = p.fill_clip(a);
            c.draw_layer(bar, 0, 0, Blend::Normal, 255, Some(clip));
            if a >= BAR_END_MINIMUM_FILL_WIDTH {
                let x = p.icon_layout.content_x + p.layout.fill_x + a - BAR_END_WIDTH;
                c.draw_layer(end, x, 0, Blend::Normal, 255, Some(p.fill_clip(p.layout.fill_width)));
            }
            c.draw_layer(stripes, stripe_phase(view.now) - STRIPE_PERIOD_PX, 0, Blend::Multiply, 255, Some(clip));
        }
        if let Some(fg) = &p.foreground {
            c.draw_layer(fg, 0, 0, Blend::Normal, 255, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripes_step_every_seventy_ms_over_ten_pixels() {
        assert_eq!((stripe_phase(0.0), stripe_phase(69.0), stripe_phase(70.0), stripe_phase(700.0)), (0, 0, 1, 0));
    }
}
