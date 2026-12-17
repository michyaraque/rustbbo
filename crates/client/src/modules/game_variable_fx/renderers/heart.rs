use std::cell::RefCell;
use std::rc::Rc;

use ahash::AHashMap;

use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::color::paint_color;
use super::super::composer::Composer;
use super::super::model::Context;
use super::bar::{BarKind, BarView};
use super::classic::{Overlays, normal_overlays};
use super::{Prebake, prebake};

const DESCRIPTION: &str = "masked heart fill";
const FILL_X: i32 = 2;
const FILL_RIGHT_PADDING: i32 = 2;
const END_POINTER_OFFSET_X: i32 = 1;
const POINTER_VERTICAL_PADDING: i32 = 2;
const FRAME_CACHE_LIMIT: usize = 256;

struct Assets {
    background: Rc<Bitmap>,
    bar: Rc<Bitmap>,
    end_pointer: Rc<Bitmap>,
    mask: Rc<Bitmap>,
    metallic: Option<Rc<Bitmap>>,
    overlays: Overlays,
}

pub struct HeartPrebake {
    assets: Assets,
    width: i32,
    height: i32,
    progress_width: i32,
    frames: RefCell<AHashMap<(u32, i32), Rc<Bitmap>>>,
}

impl HeartPrebake {
    fn create(ctx: &Context) -> Result<Self, String> {
        let metallic = paint_color(ctx.config.color, &ctx.config.extra).metallic;
        let layer = |name: &str| ctx.layer(name, DESCRIPTION);
        let darkening =
            layer(if metallic { "variablefx_masked_heart_fill_darkening_metallic" } else { "variablefx_masked_heart_fill_darkening" })?;
        let lighting =
            layer(if metallic { "variablefx_masked_heart_fill_lighting_metallic" } else { "variablefx_masked_heart_fill_lighting" })?;
        let assets = Assets {
            background: layer("variablefx_masked_heart_fill_background")?,
            bar: layer("variablefx_masked_heart_fill_bar")?,
            end_pointer: layer("variablefx_masked_heart_fill_end_pointer")?,
            mask: layer("variablefx_masked_heart_fill_mask")?,
            metallic: if metallic { Some(layer("variablefx_masked_heart_fill_metallic")?) } else { None },
            overlays: normal_overlays(&darkening, &lighting),
        };
        let (width, height) = (assets.background.width, assets.background.height);
        Ok(Self {
            width,
            height,
            progress_width: (width - FILL_X - FILL_RIGHT_PADDING).max(0),
            assets,
            frames: RefCell::new(AHashMap::new()),
        })
    }

    fn frame(&self, argb: u32, filled: i32) -> Rc<Bitmap> {
        let filled = filled.clamp(0, self.progress_width);
        let mut frames = self.frames.borrow_mut();
        if let Some(f) = frames.get(&(argb, filled)) {
            return f.clone();
        }
        if frames.len() >= FRAME_CACHE_LIMIT {
            frames.clear();
        }
        let frame = Rc::new(self.create_frame(argb, filled));
        frames.insert((argb, filled), frame.clone());
        frame
    }

    fn create_frame(&self, argb: u32, filled: i32) -> Bitmap {
        let mut out = Bitmap::new(self.width, self.height);
        let a = &self.assets;
        let mut c = Composer::new(&mut out);
        c.draw_layer(&a.background, 0, 0, Blend::Normal, 255, None);
        if filled > 0 {
            let clip = Some(Rect::new(FILL_X, 0, filled, self.height));
            c.draw_tinted_layer(&a.bar, 0, 0, argb, Blend::Normal, 255, clip);
            let s = FILL_X + filled - 1;
            let mask_x = if a.mask.width >= self.width { 0 } else { s - a.mask.width / 2 };
            let mask_y = if a.mask.height >= self.height { 0 } else { (self.height - a.mask.height) / 2 };
            let pointer_clip = Rect::new(s, POINTER_VERTICAL_PADDING, 1, (self.height - POINTER_VERTICAL_PADDING * 2).max(0));
            c.draw_masked_layer(
                &a.end_pointer,
                &a.mask,
                s - END_POINTER_OFFSET_X,
                0,
                mask_x,
                mask_y,
                Blend::Multiply,
                255,
                Some(pointer_clip),
            );
            if let Some(metallic) = &a.metallic {
                c.draw_layer(metallic, 0, 0, Blend::Add, 255, clip);
            }
            for (blend, layer) in &a.overlays {
                c.draw_layer(layer, 0, 0, *blend, 255, clip);
            }
        }
        out
    }
}

pub struct Heart {
    prebake: Rc<HeartPrebake>,
}

impl Heart {
    pub fn new(ctx: &Context) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Heart(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Heart(Rc::new(HeartPrebake::create(ctx)?))),
        )?;
        Ok(Self { prebake })
    }
}

impl BarKind for Heart {
    fn frame_size(&self) -> (i32, i32) {
        (self.prebake.width, self.prebake.height)
    }

    fn progress_pixel_width(&self) -> i32 {
        self.prebake.progress_width
    }

    fn render(&mut self, target: &mut Bitmap, view: BarView) {
        let frame = self.prebake.frame(view.fill_argb, view.filled);
        Composer::new(target).draw_layer(&frame, 0, 0, Blend::Normal, 255, None);
    }
}
