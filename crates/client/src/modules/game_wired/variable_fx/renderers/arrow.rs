use std::rc::Rc;

use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::color::paint_color;
use super::super::composer::Composer;
use super::super::ids::Width;
use super::super::layout::{BAR_ICON_CONTENT_Y_OFFSET_PX, ConfiguredIcon, IconAlignment, IconOverlayLayout};
use super::super::model::Context;
use super::bar::{BarKind, BarView};
use super::classic::{BarLayout, Overlays, draw_background, metallic_overlays, normal_overlays};
use super::{Prebake, prebake, segment_count};

const DESCRIPTION: &str = "arrow progress bar";
const FRAME_HEIGHT: i32 = 13;
const FRAME_SIDE_WIDTH: i32 = 3;
const FILL_Y: i32 = 3;
const FILL_HEIGHT: i32 = 7;
const ARROW_WIDTH: i32 = 9;
const BAR_CHUNK_WIDTH: i32 = 11;
const FIRST_SPLITTER_X: i32 = 7;

fn default_arrows(w: Width) -> i32 {
    match w {
        Width::ExtraSmall => 3,
        Width::Small => 4,
        Width::Large => 8,
        Width::ExtraLarge => 10,
        _ => 6,
    }
}

pub struct ArrowPrebake {
    chunk: Rc<Bitmap>,
    metallic: Option<Rc<Bitmap>>,
    overlays: Overlays,
    background: Bitmap,
    foreground: Bitmap,
    bar: Option<Bitmap>,
    icon_layout: IconOverlayLayout,
    layout: BarLayout,
}

impl ArrowPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let config = &ctx.config;
        let paint = paint_color(config.color, &config.extra);
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let background = layer("variablefx_arrow_bar_background")?;
        let chunk = layer("variablefx_arrow_bar_chunk")?;
        let darkening = layer("variablefx_arrow_bar_darkening")?;
        let lighting = layer("variablefx_arrow_bar_lighting")?;
        let metallic = if paint.metallic { Some(layer("variablefx_arrow_bar_metallic")?) } else { None };
        let splitter = layer("variablefx_arrow_bar_splitter")?;
        let splitter_left = layer("variablefx_arrow_bar_splitter_left")?;
        let arrows = segment_count(config.width, &config.extra, default_arrows);
        let fill_width = arrows * ARROW_WIDTH;
        let layout = BarLayout {
            fill_height: FILL_HEIGHT,
            fill_width,
            fill_x: FRAME_SIDE_WIDTH,
            fill_y: FILL_Y,
            height: FRAME_HEIGHT,
            slice_left: FRAME_SIDE_WIDTH,
            slice_right: FRAME_SIDE_WIDTH,
            width: fill_width + FRAME_SIDE_WIDTH * 2,
        };
        let icon = ConfiguredIcon::resolve(&ctx.assets, &config.extra)?;
        let alignment = IconAlignment::resolve(&config.extra);
        let icon_layout = IconOverlayLayout::for_bar(layout.width, layout.height, icon.as_ref(), alignment, BAR_ICON_CONTENT_Y_OFFSET_PX);
        let (fw, fh) = (icon_layout.frame_width, icon_layout.frame_height);
        let (x, y) = (icon_layout.content_x + layout.fill_x, icon_layout.content_y + layout.fill_y);
        let clip = Some(Rect::new(x, y, layout.fill_width, layout.fill_height));
        let mut background_prebake = Bitmap::new(fw, fh);
        draw_background(&mut background_prebake, &background, &layout, &icon_layout);
        let mut foreground = Bitmap::new(fw, fh);
        {
            let mut c = Composer::new(&mut foreground);
            c.clear();
            c.draw_layer(&splitter_left, x, y, Blend::Normal, 255, clip);
            let mut at = FIRST_SPLITTER_X;
            while at < layout.fill_width {
                c.draw_layer(&splitter, x + at, y, Blend::Normal, 255, clip);
                at += ARROW_WIDTH;
            }
            if let Some(icon) = &icon {
                c.draw_layer(&icon.bitmap, icon_layout.icon_x, icon_layout.icon_y, Blend::Normal, 255, None);
            }
        }
        let overlays = if paint.metallic { metallic_overlays(&darkening, &lighting) } else { normal_overlays(&darkening, &lighting) };
        let mut prebake = Self { chunk, metallic, overlays, background: background_prebake, foreground, bar: None, icon_layout, layout };
        if !config.color.is_dynamic() {
            let mut bar = Bitmap::new(fw, fh);
            prebake.draw_bar(&mut bar, 0xFF00_0000 | paint.rgb);
            prebake.bar = Some(bar);
        }
        Ok(prebake)
    }

    fn fill_clip(&self, width: i32) -> Rect {
        let (l, i) = (&self.layout, &self.icon_layout);
        Rect::new(i.content_x + l.fill_x, i.content_y + l.fill_y, width, l.fill_height)
    }

    fn draw_bar(&self, target: &mut Bitmap, argb: u32) {
        let mut chunk = Bitmap::new(BAR_CHUNK_WIDTH, FILL_HEIGHT);
        {
            let mut c = Composer::new(&mut chunk);
            c.clear();
            c.draw_tinted_layer(&self.chunk, 0, 0, argb, Blend::Normal, 255, None);
            if let Some(metallic) = &self.metallic {
                c.draw_layer(metallic, 0, 0, Blend::Add, 255, None);
            }
            for (blend, layer) in &self.overlays {
                c.draw_layer(layer, 0, 0, *blend, 255, None);
            }
        }
        let (l, i) = (&self.layout, &self.icon_layout);
        let clip = self.fill_clip(l.fill_width);
        let mut c = Composer::new(target);
        c.clear();
        let mut at = 0;
        while at < l.fill_width {
            c.draw_layer(&chunk, i.content_x + l.fill_x + at, i.content_y + l.fill_y, Blend::Normal, 255, Some(clip));
            at += ARROW_WIDTH;
        }
    }
}

pub struct Arrow {
    prebake: Rc<ArrowPrebake>,
    cache: Option<Bitmap>,
    cache_argb: Option<u32>,
}

impl Arrow {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Arrow(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Arrow(Rc::new(ArrowPrebake::create(ctx)?))),
        )?;
        let cache = prebake.bar.is_none().then(|| Bitmap::new(prebake.icon_layout.frame_width, prebake.icon_layout.frame_height));
        Ok(Self { prebake, cache, cache_argb: None })
    }
}

impl BarKind for Arrow {
    fn frame_size(&self) -> (i32, i32) {
        (self.prebake.icon_layout.frame_width, self.prebake.icon_layout.frame_height)
    }

    fn progress_pixel_width(&self) -> i32 {
        self.prebake.layout.fill_width
    }

    fn render(&mut self, target: &mut Bitmap, view: BarView) {
        if let Some(cache) = self.cache.as_mut()
            && self.cache_argb != Some(view.fill_argb)
        {
            self.cache_argb = Some(view.fill_argb);
            self.prebake.draw_bar(cache, view.fill_argb);
        }
        let p = &self.prebake;
        let Some(bar) = p.bar.as_ref().or(self.cache.as_ref()) else { return };
        let mut c = Composer::new(target);
        c.draw_layer(&p.background, 0, 0, Blend::Normal, 255, None);
        if view.filled > 0 {
            c.draw_layer(bar, 0, 0, Blend::Normal, 255, Some(p.fill_clip(view.filled)));
        }
        c.draw_layer(&p.foreground, 0, 0, Blend::Normal, 255, None);
    }
}
