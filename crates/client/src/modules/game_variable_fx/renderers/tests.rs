use std::rc::Rc;

use proto::messages::VariableFxConfig;

use super::super::assets::FxAssets;
use super::super::bitmap::Bitmap;
use super::super::ids::RendererClass;
use super::super::model::{ConfigData, Context, StatusData};
use super::Renderer;

const LAYERS: &[&str] = &[
    "arrow_bar_background",
    "arrow_bar_chunk",
    "arrow_bar_darkening",
    "arrow_bar_lighting",
    "arrow_bar_metallic",
    "arrow_bar_splitter",
    "arrow_bar_splitter_left",
    "block_bar_background",
    "block_bar_darkening",
    "block_bar_fill",
    "block_bar_lighting",
    "block_bar_metallic",
    "block_bar_splitters",
    "boss_health_bar_background",
    "boss_health_bar_darkening",
    "boss_health_bar_fill",
    "boss_health_bar_lighting",
    "boss_health_bar_metallic",
    "classic_bar_background",
    "classic_bar_darkening",
    "classic_bar_fill",
    "classic_bar_lighting",
    "classic_bar_metallic",
    "classic_mini_bar_background",
    "classic_mini_bar_darkening",
    "classic_mini_bar_fill",
    "classic_mini_bar_lighting",
    "classic_mini_bar_metallic",
    "health_bar_background",
    "health_bar_darkening",
    "health_bar_fill",
    "health_bar_lighting",
    "level_details_background",
    "level_details_darkening",
    "level_details_frame",
    "level_details_lighting",
    "level_with_progress_background",
    "level_with_progress_darkening",
    "level_with_progress_frame",
    "level_with_progress_lighting",
    "masked_heart_fill_background",
    "masked_heart_fill_bar",
    "masked_heart_fill_darkening",
    "masked_heart_fill_end_pointer",
    "masked_heart_fill_lighting",
    "masked_heart_fill_mask",
    "number_blocky_darkening",
    "number_blocky_lighting",
    "number_blocky_numbers",
    "number_freeze_style_numbers",
    "numbers_large",
    "numbers_small",
    "stacked_health_points_background",
    "stacked_health_points_darkening",
    "stacked_health_points_lighting",
    "striped_bar_background",
    "striped_bar_darkening",
    "striped_bar_fill",
    "striped_bar_lighting",
    "striped_bar_stripe",
    "thermometer_health_points_background",
    "thermometer_health_points_darkening",
    "thermometer_health_points_fill",
    "thermometer_health_points_lighting",
    "thermometer_health_points_splitters",
    "thermometer_health_points_top",
    "icon_food",
];

fn solid(w: i32, h: i32) -> Bitmap {
    let mut b = Bitmap::new(w, h);
    b.fill(b.bounds(), 0xFF80_8080);
    b
}

fn assets() -> Rc<FxAssets> {
    let names: Vec<String> = LAYERS.iter().map(|n| format!("variablefx_{n}")).collect();
    let images = names
        .iter()
        .map(|n| {
            let size = if n.contains("number") {
                (200, 110)
            } else if n.ends_with("icon_food") {
                (12, 12)
            } else {
                (24, 13)
            };
            (n.as_str(), solid(size.0, size.1))
        })
        .collect();
    Rc::new(FxAssets::with_images(images))
}

fn context(category: i32, renderer: i32, extra: &[(&str, &str)], value: i64) -> Context {
    let config = VariableFxConfig {
        config_id: 1,
        category_id: category,
        color_id: 1000,
        width_id: 2,
        renderer_id: renderer,
        default_min_value: 0,
        default_max_value: 10,
        extra: extra.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        ..VariableFxConfig::default()
    };
    let status = StatusData { value: value as f64, override_range: None, extra: Vec::new(), is_initialize: true };
    Context::new(assets(), Rc::new(ConfigData::from_message(&config)), status)
}

fn settle(r: &mut Renderer) -> (i32, i32) {
    let mut now = 0.0;
    while r.needs_update(now) && now < 20_000.0 {
        r.update(now);
        now += 16.0;
    }
    (r.frame().width(), r.frame().height())
}

type RendererCase<'a> = (RendererClass, i32, &'a [(&'a str, &'a str)]);

#[test]
fn every_renderer_class_produces_a_frame() {
    let cases: &[RendererCase] = &[
        (RendererClass::ClassicProgressBar, 1, &[]),
        (RendererClass::ClassicMiniProgressBar, 1, &[]),
        (RendererClass::HealthProgressBar, 0, &[]),
        (RendererClass::BossHealthBar, 4, &[("icon", "food"), ("icon_alignment", "double")]),
        (RendererClass::BlockProgressBar, 3, &[("icon", "food")]),
        (RendererClass::StripedProgressBar, 1, &[]),
        (RendererClass::ArrowProgressBar, 1, &[("segments", "4")]),
        (RendererClass::MaskedHeartFill, 0, &[]),
        (RendererClass::ThermometerHealthPoints, 0, &[]),
        (RendererClass::StackedHealthPoints, 0, &[]),
        (RendererClass::RecolorableNumberDisplay, 5, &[("design", "blocky")]),
        (RendererClass::BakedColorNumberDisplay, 5, &[("design", "freeze_style")]),
        (RendererClass::LevelWithProgress, 2, &[("sub_renderer", "2")]),
        (RendererClass::LevelDetails, 2, &[]),
    ];
    for &(class, category, extra) in cases {
        let ctx = context(category, -1, extra, 6);
        let mut r = Renderer::of_class(class, &ctx, 0.0).unwrap_or_else(|e| panic!("{class:?}: {e}"));
        let (w, h) = settle(&mut r);
        assert!(w > 0 && h > 0, "{class:?} drew nothing");
    }
}

#[test]
fn classic_bar_frame_matches_the_medium_width() {
    let ctx = context(1, 0, &[], 5);
    let mut r = Renderer::of_class(RendererClass::ClassicProgressBar, &ctx, 0.0).unwrap();
    assert_eq!(settle(&mut r), (61, 13));
}

#[test]
fn block_bar_with_icon_grows_by_the_icon() {
    let ctx = context(1, 2, &[("icon", "food")], 5);
    let mut r = Renderer::of_class(RendererClass::BlockProgressBar, &ctx, 0.0).unwrap();
    assert_eq!(settle(&mut r), (6 * 8 - 1 + 6 + 7, 15));
}

#[test]
fn number_display_widths_follow_the_digits() {
    let ctx = context(5, 200, &[("design", "blocky")], -12);
    let mut r = Renderer::of_class(RendererClass::RecolorableNumberDisplay, &ctx, 0.0).unwrap();
    assert_eq!(settle(&mut r), (13 + 9 + 13 + 6, 22));
}

#[test]
fn unknown_designs_and_missing_layers_fail() {
    let ctx = context(5, 200, &[("design", "comic")], 1);
    assert!(Renderer::of_class(RendererClass::RecolorableNumberDisplay, &ctx, 0.0).is_err());
    let ctx = context(1, 2, &[("icon", "nothing")], 1);
    assert!(Renderer::of_class(RendererClass::BlockProgressBar, &ctx, 0.0).is_err());
}

#[test]
fn value_changes_animate_the_bar() {
    let ctx = context(1, 0, &[], 0);
    let mut r = Renderer::of_class(RendererClass::ClassicProgressBar, &ctx, 0.0).unwrap();
    settle(&mut r);
    let mut next = context(1, 0, &[], 10);
    next.status.is_initialize = false;
    next.config = ctx.config.clone();
    r.update_data(next, 1000.0);
    assert!(r.needs_update(1000.0));
    let before = r.frame().update_id;
    r.update(1100.0);
    assert!(r.frame().update_id > before);
}
