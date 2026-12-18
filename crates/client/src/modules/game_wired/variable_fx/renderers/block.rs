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

const DESCRIPTION: &str = "block progress bar";
const BLOCK_WIDTH: i32 = 7;
const SPLITTER_WIDTH: i32 = 1;
const FRAME_SIDE_WIDTH: i32 = 3;
const FRAME_HEIGHT: i32 = 13;
const FILL_Y: i32 = 3;
const FILL_HEIGHT: i32 = 7;
const BLOCK_STEP_WIDTH: i32 = BLOCK_WIDTH + SPLITTER_WIDTH;

fn default_blocks(w: Width) -> i32 {
    match w {
        Width::ExtraSmall => 3,
        Width::Small => 4,
        Width::Large => 8,
        Width::ExtraLarge => 10,
        _ => 6,
    }
}

struct Assets {
    bar: Rc<Bitmap>,
    metallic: Option<Rc<Bitmap>>,
    overlays: Overlays,
}

pub struct BlockPrebake {
    assets: Assets,
    background: Bitmap,
    foreground: Bitmap,
    bar: Option<Bitmap>,
    icon_layout: IconOverlayLayout,
    layout: BarLayout,
}

impl BlockPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let config = &ctx.config;
        let paint = paint_color(config.color, &config.extra);
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let darkening = layer("variablefx_block_bar_darkening")?;
        let lighting = layer("variablefx_block_bar_lighting")?;
        let background = layer("variablefx_block_bar_background")?;
        let splitters = layer("variablefx_block_bar_splitters")?;
        let assets = Assets {
            bar: layer("variablefx_block_bar_fill")?,
            metallic: if paint.metallic { Some(layer("variablefx_block_bar_metallic")?) } else { None },
            overlays: if paint.metallic { metallic_overlays(&darkening, &lighting) } else { normal_overlays(&darkening, &lighting) },
        };
        let blocks = segment_count(config.width, &config.extra, default_blocks);
        let fill_width = blocks * BLOCK_WIDTH + (blocks - 1) * SPLITTER_WIDTH;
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
        let mut background_prebake = Bitmap::new(fw, fh);
        draw_background(&mut background_prebake, &background, &layout, &icon_layout);
        let mut foreground = Bitmap::new(fw, fh);
        {
            let mut c = Composer::new(&mut foreground);
            c.clear();
            for o in 1..=blocks {
                let x = icon_layout.content_x + layout.fill_x + o * BLOCK_STEP_WIDTH - SPLITTER_WIDTH;
                c.draw_tiled_chunk(
                    &splitters,
                    Rect::new(0, layout.fill_y, SPLITTER_WIDTH, layout.fill_height),
                    x,
                    icon_layout.content_y + layout.fill_y,
                    SPLITTER_WIDTH,
                    layout.fill_height,
                    Blend::Normal,
                    255,
                    None,
                );
            }
            if let Some(icon) = &icon {
                c.draw_layer(&icon.bitmap, icon_layout.icon_x, icon_layout.icon_y, Blend::Normal, 255, None);
            }
        }
        let mut prebake = Self { assets, background: background_prebake, foreground, bar: None, icon_layout, layout };
        if !config.color.is_dynamic() {
            let mut bar = Bitmap::new(fw, fh);
            prebake.draw_bar(&mut bar, 0xFF00_0000 | paint.rgb);
            prebake.bar = Some(bar);
        }
        Ok(prebake)
    }

    fn progress_clip(&self, width: i32) -> Rect {
        let (l, i) = (&self.layout, &self.icon_layout);
        Rect::new(i.content_x + l.fill_x, i.content_y + l.fill_y, width, l.fill_height)
    }

    fn draw_bar(&self, target: &mut Bitmap, argb: u32) {
        let (l, i) = (&self.layout, &self.icon_layout);
        let clip = self.progress_clip(l.fill_width);
        let mut c = Composer::new(target);
        c.clear();
        c.fill_rect(i.content_x + l.fill_x, i.content_y + l.fill_y, l.fill_width, l.fill_height, argb);
        let repeated = |c: &mut Composer, layer: &Bitmap, blend: Blend| {
            if clip.w > 0 {
                c.draw_tiled_chunk(
                    layer,
                    Rect::new(0, 0, BLOCK_STEP_WIDTH, l.fill_height),
                    i.content_x + l.fill_x,
                    i.content_y + l.fill_y,
                    l.fill_width,
                    l.fill_height,
                    blend,
                    255,
                    Some(clip),
                );
            }
        };
        repeated(&mut c, &self.assets.bar, Blend::Multiply);
        if let Some(metallic) = &self.assets.metallic {
            repeated(&mut c, metallic, Blend::Normal);
        }
        for (blend, layer) in &self.assets.overlays {
            repeated(&mut c, layer, *blend);
        }
    }
}

pub struct Block {
    prebake: Rc<BlockPrebake>,
    cache: Option<Bitmap>,
    cache_argb: Option<u32>,
}

impl Block {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Block(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Block(Rc::new(BlockPrebake::create(ctx)?))),
        )?;
        let cache = prebake.bar.is_none().then(|| Bitmap::new(prebake.icon_layout.frame_width, prebake.icon_layout.frame_height));
        Ok(Self { prebake, cache, cache_argb: None })
    }
}

impl BarKind for Block {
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
            c.draw_layer(bar, 0, 0, Blend::Normal, 255, Some(p.progress_clip(view.filled)));
        }
        c.draw_layer(&p.foreground, 0, 0, Blend::Normal, 255, None);
    }
}
