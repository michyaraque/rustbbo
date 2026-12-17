use std::rc::Rc;

use super::super::bitmap::{Bitmap, Blend, Rect};
use super::super::color::paint_color;
use super::super::composer::Composer;
use super::super::ids::Width;
use super::super::layout::{BAR_ICON_CONTENT_Y_OFFSET_PX, ConfiguredIcon, IconAlignment, IconOverlayLayout};
use super::super::model::Context;
use super::bar::{BarKind, BarView};
use super::{Prebake, prebake};

#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub fill_x: i32,
    pub fill_y: i32,
    pub slice_left: i32,
    pub slice_right: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconStyle {
    Bar,
    Boss,
}

#[derive(Debug, Clone, Copy)]
pub struct Spec {
    description: &'static str,
    background: &'static str,
    bar: &'static str,
    darkening: &'static str,
    lighting: &'static str,
    metallic: Option<&'static str>,
    metrics: Metrics,
    overlay_slice: (i32, i32),
    end_width: i32,
    end_min_fill: i32,
    body_includes_end: bool,
    end_right_padding: i32,
    end_base_right_padding: i32,
    separate_end_overlay: bool,
    widths: fn(Width) -> i32,
    icons: IconStyle,
}

fn classic_widths(w: Width) -> i32 {
    match w {
        Width::ExtraSmall => 29,
        Width::Small => 45,
        Width::Large => 77,
        Width::ExtraLarge => 93,
        _ => 61,
    }
}

fn health_widths(w: Width) -> i32 {
    match w {
        Width::Small => 32,
        Width::Large => 64,
        _ => 48,
    }
}

fn boss_widths(w: Width) -> i32 {
    match w {
        Width::Large => 100,
        Width::BigMahoosiveChonky => 200,
        _ => 150,
    }
}

pub fn classic_frame_width(w: Width) -> i32 {
    classic_widths(w)
}

const CLASSIC_METRICS: Metrics = Metrics { fill_x: 1, fill_y: 1, slice_left: 2, slice_right: 2 };

impl Spec {
    pub const CLASSIC: Self = Self {
        description: "classic progress bar",
        background: "variablefx_classic_bar_background",
        bar: "variablefx_classic_bar_fill",
        darkening: "variablefx_classic_bar_darkening",
        lighting: "variablefx_classic_bar_lighting",
        metallic: Some("variablefx_classic_bar_metallic"),
        metrics: CLASSIC_METRICS,
        overlay_slice: (3, 3),
        end_width: 2,
        end_min_fill: 4,
        body_includes_end: true,
        end_right_padding: 1,
        end_base_right_padding: 1,
        separate_end_overlay: false,
        widths: classic_widths,
        icons: IconStyle::Bar,
    };

    pub const CLASSIC_MINI: Self = Self {
        description: "classic mini progress bar",
        background: "variablefx_classic_mini_bar_background",
        bar: "variablefx_classic_mini_bar_fill",
        darkening: "variablefx_classic_mini_bar_darkening",
        lighting: "variablefx_classic_mini_bar_lighting",
        metallic: Some("variablefx_classic_mini_bar_metallic"),
        ..Self::CLASSIC
    };

    pub const HEALTH: Self = Self {
        description: "health progress bar",
        background: "variablefx_health_bar_background",
        bar: "variablefx_health_bar_fill",
        darkening: "variablefx_health_bar_darkening",
        lighting: "variablefx_health_bar_lighting",
        metallic: None,
        overlay_slice: (1, 1),
        end_width: 1,
        end_min_fill: 1,
        body_includes_end: false,
        end_right_padding: 0,
        end_base_right_padding: 1,
        separate_end_overlay: true,
        widths: health_widths,
        ..Self::CLASSIC
    };

    pub const BOSS: Self = Self {
        description: "boss health bar",
        background: "variablefx_boss_health_bar_background",
        bar: "variablefx_boss_health_bar_fill",
        darkening: "variablefx_boss_health_bar_darkening",
        lighting: "variablefx_boss_health_bar_lighting",
        metallic: Some("variablefx_boss_health_bar_metallic"),
        metrics: Metrics { fill_x: 4, fill_y: 4, slice_left: 2, slice_right: 2 },
        overlay_slice: (2, 2),
        widths: boss_widths,
        icons: IconStyle::Boss,
        ..Self::CLASSIC
    };
}

#[derive(Debug, Clone, Copy)]
pub struct BarLayout {
    pub fill_height: i32,
    pub fill_width: i32,
    pub fill_x: i32,
    pub fill_y: i32,
    pub height: i32,
    pub slice_left: i32,
    pub slice_right: i32,
    pub width: i32,
}

impl BarLayout {
    pub fn background_slice_left(&self) -> i32 {
        (self.fill_x + self.slice_left).max(0)
    }

    pub fn background_slice_right(&self) -> i32 {
        (self.width - self.fill_x - self.fill_width + self.slice_right).max(0)
    }
}

pub type Overlays = Vec<(Blend, Rc<Bitmap>)>;

pub fn normal_overlays(darkening: &Rc<Bitmap>, lighting: &Rc<Bitmap>) -> Overlays {
    vec![(Blend::Multiply, darkening.clone()), (Blend::Add, lighting.clone())]
}

pub fn metallic_overlays(darkening: &Rc<Bitmap>, lighting: &Rc<Bitmap>) -> Overlays {
    vec![
        (Blend::Add, lighting.clone()),
        (Blend::Multiply, darkening.clone()),
        (Blend::Add, lighting.clone()),
        (Blend::Multiply, darkening.clone()),
    ]
}

struct Assets {
    background: Rc<Bitmap>,
    bar: Rc<Bitmap>,
    metallic: Option<Rc<Bitmap>>,
    overlays: Overlays,
}

pub struct ClassicPrebake {
    spec: Spec,
    assets: Assets,
    background: Bitmap,
    bar: Option<Bitmap>,
    bar_end: Option<Bitmap>,
    icon: Option<ConfiguredIcon>,
    icon_layout: IconOverlayLayout,
    layout: BarLayout,
}

pub fn draw_background(target: &mut Bitmap, background: &Bitmap, layout: &BarLayout, icon: &IconOverlayLayout) {
    let mut c = Composer::new(target);
    c.clear();
    c.draw_three_slice(
        background,
        layout.background_slice_left(),
        layout.background_slice_right(),
        layout.width,
        icon.content_x,
        icon.content_y,
        Blend::Normal,
        255,
        None,
        None,
    );
}

impl ClassicPrebake {
    fn create(ctx: &Context, spec: Spec) -> Result<Self, String> {
        let config = &ctx.config;
        let paint = paint_color(config.color, &config.extra);
        let layer = |name: &str| ctx.layer(name, spec.description);
        let background = layer(spec.background)?;
        let darkening = layer(spec.darkening)?;
        let lighting = layer(spec.lighting)?;
        let assets = Assets {
            background: background.clone(),
            bar: layer(spec.bar)?,
            metallic: match (paint.metallic, spec.metallic) {
                (true, Some(name)) => Some(layer(name)?),
                _ => None,
            },
            overlays: if paint.metallic { metallic_overlays(&darkening, &lighting) } else { normal_overlays(&darkening, &lighting) },
        };
        let m = spec.metrics;
        let width = (spec.widths)(config.width);
        let layout = BarLayout {
            fill_height: (background.height - m.fill_y * 2).max(1),
            fill_width: (width - m.fill_x * 2).max(0),
            fill_x: m.fill_x,
            fill_y: m.fill_y,
            height: background.height,
            slice_left: m.slice_left,
            slice_right: m.slice_right,
            width,
        };
        let icon = ConfiguredIcon::resolve(&ctx.assets, &config.extra)?;
        let alignment = IconAlignment::resolve(&config.extra);
        let content_offset = match (spec.icons, alignment) {
            (IconStyle::Boss, IconAlignment::Right | IconAlignment::Double) => 0,
            _ => BAR_ICON_CONTENT_Y_OFFSET_PX,
        };
        let icon_layout = IconOverlayLayout::for_bar(layout.width, layout.height, icon.as_ref(), alignment, content_offset);
        let mut background_prebake = Bitmap::new(icon_layout.frame_width, icon_layout.frame_height);
        draw_background(&mut background_prebake, &assets.background, &layout, &icon_layout);
        let mut prebake = Self { spec, assets, background: background_prebake, bar: None, bar_end: None, icon, icon_layout, layout };
        if !config.color.is_dynamic() {
            let mut bar = Bitmap::new(prebake.icon_layout.frame_width, prebake.icon_layout.frame_height);
            let mut end = Bitmap::new(spec.end_width, prebake.layout.height);
            prebake.draw_bar(&mut bar, &mut end, 0xFF00_0000 | paint.rgb);
            prebake.bar = Some(bar);
            prebake.bar_end = Some(end);
        }
        Ok(prebake)
    }

    fn full_fill_clip(&self) -> Rect {
        let (l, i) = (&self.layout, &self.icon_layout);
        Rect::new(i.content_x + l.fill_x, i.content_y + l.fill_y, l.fill_width, l.fill_height)
    }

    fn draw_overlay(&self, c: &mut Composer, layer: &Bitmap, blend: Blend) {
        let (l, i) = (&self.layout, &self.icon_layout);
        if l.fill_width > 0 {
            let (left, right) = self.spec.overlay_slice;
            c.draw_three_slice(layer, left, right, l.fill_width, i.content_x + l.fill_x, i.content_y + l.fill_y, blend, 255, None, None);
        }
    }

    fn draw_bar(&self, bar: &mut Bitmap, end: &mut Bitmap, argb: u32) {
        let (l, i) = (self.layout, &self.icon_layout);
        {
            let mut c = Composer::new(bar);
            c.clear();
            c.draw_three_slice(
                &self.assets.bar,
                l.slice_left,
                l.slice_right,
                l.fill_width,
                i.content_x + l.fill_x,
                i.content_y + l.fill_y,
                Blend::Normal,
                255,
                Some(self.full_fill_clip()),
                Some(argb),
            );
            if let Some(metallic) = &self.assets.metallic {
                self.draw_overlay(&mut c, metallic, Blend::Add);
            }
            for (blend, layer) in &self.assets.overlays {
                self.draw_overlay(&mut c, layer, *blend);
            }
        }
        self.draw_bar_end(end, bar);
    }

    fn draw_bar_end(&self, end: &mut Bitmap, bar: &Bitmap) {
        let (l, i, s) = (&self.layout, &self.icon_layout, &self.spec);
        let y = i.content_y;
        let mut c = Composer::new(end);
        c.clear();
        if s.separate_end_overlay {
            let x = i.content_x + l.width - s.end_base_right_padding - s.end_width;
            c.draw_layer(bar, -x, -y, Blend::Normal, 255, None);
            let offset = l.fill_width - s.end_right_padding - s.end_width;
            let (left, right) = s.overlay_slice;
            let layers = self.assets.metallic.iter().map(|m| (Blend::Add, m)).chain(self.assets.overlays.iter().map(|(b, m)| (*b, m)));
            for (blend, layer) in layers {
                c.draw_three_slice(layer, left, right, l.fill_width, -offset, l.fill_y, blend, 255, None, None);
            }
            return;
        }
        let x = i.content_x + l.width - s.end_right_padding - s.end_width;
        c.draw_layer(bar, -x, -y, Blend::Normal, 255, None);
    }
}

pub struct Classic {
    prebake: Rc<ClassicPrebake>,
    bar_cache: Option<(Bitmap, Bitmap)>,
    cache_argb: Option<u32>,
}

impl Classic {
    pub fn new(ctx: &Context, spec: Spec) -> Result<Self, String> {
        let prebake = prebake(
            &ctx.config,
            |p| match p {
                Prebake::Classic(c) => Some(c.clone()),
                _ => None,
            },
            || Ok(Prebake::Classic(Rc::new(ClassicPrebake::create(ctx, spec)?))),
        )?;
        let bar_cache = prebake.bar.is_none().then(|| {
            (
                Bitmap::new(prebake.icon_layout.frame_width, prebake.icon_layout.frame_height),
                Bitmap::new(prebake.spec.end_width, prebake.layout.height),
            )
        });
        Ok(Self { prebake, bar_cache, cache_argb: None })
    }

    fn refresh_cache(&mut self, argb: u32) {
        if let Some((bar, end)) = self.bar_cache.as_mut()
            && self.cache_argb != Some(argb)
        {
            self.cache_argb = Some(argb);
            self.prebake.draw_bar(bar, end, argb);
        }
    }
}

impl BarKind for Classic {
    fn frame_size(&self) -> (i32, i32) {
        (self.prebake.icon_layout.frame_width, self.prebake.icon_layout.frame_height)
    }

    fn progress_pixel_width(&self) -> i32 {
        self.prebake.layout.fill_width
    }

    fn render(&mut self, target: &mut Bitmap, view: BarView) {
        self.refresh_cache(view.fill_argb);
        let p = &self.prebake;
        let (l, i, s) = (&p.layout, &p.icon_layout, &p.spec);
        let (bar, end) = match (&p.bar, &p.bar_end, &self.bar_cache) {
            (Some(bar), Some(end), _) => (bar, end),
            (_, _, Some((bar, end))) => (bar, end),
            _ => return,
        };
        let mut c = Composer::new(target);
        c.draw_layer(&p.background, 0, 0, Blend::Normal, 255, None);
        let a = view.filled;
        if a > 0 {
            let body = if s.body_includes_end { a } else { (a - s.end_width).max(0) };
            c.draw_layer(
                bar,
                0,
                0,
                Blend::Normal,
                255,
                Some(Rect::new(i.content_x + l.fill_x, i.content_y + l.fill_y, body, l.fill_height)),
            );
            if a >= s.end_min_fill {
                c.draw_layer(end, i.content_x + l.fill_x + a - s.end_width, i.content_y, Blend::Normal, 255, Some(p.full_fill_clip()));
            }
        }
        if let Some(icon) = &p.icon {
            match s.icons {
                IconStyle::Bar => c.draw_layer(&icon.bitmap, i.icon_x, i.icon_y, Blend::Normal, 255, None),
                IconStyle::Boss => {
                    for at in &i.placements {
                        c.draw_layer(&icon.bitmap, at.x, at.y, Blend::Normal, 255, None);
                    }
                }
            }
        }
    }
}
