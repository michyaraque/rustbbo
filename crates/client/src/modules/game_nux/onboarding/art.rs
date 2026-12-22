use assets::fetch::Http;
use assets::image::{Rgba, decode_png_premultiplied};
use crossbeam_channel::{Receiver, bounded};
use platform::task;
use render::TexRect;

use crate::content::{Bundle, UiContent};
use crate::engine::assets::AssetStore;

const LOADER_UI: &str = "loader-ui";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Content,
    Loader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    entry: &'static str,
    key: &'static str,
    source: Source,
}

const fn content(entry: &'static str) -> Picture {
    Picture { entry, key: entry, source: Source::Content }
}

const fn loader(entry: &'static str, key: &'static str) -> Picture {
    Picture { entry, key, source: Source::Loader }
}

pub const LOGO: Picture = content("logo_new_png");
pub const TILE: Picture = content("hitchTile_png");
pub const HALO: Picture = content("avatar_halo_png");
pub const GLOW: Picture = content("avatar_glow_png");
pub const NAME_OK: Picture = content("icon_name_ok_png");
pub const NAME_ALERT: Picture = content("icon_name_alert_png");
pub const ALERT_BOX: Picture = content("input_error_alert_hitch_png");
pub const ROOM_CHOSEN: Picture = content("icon_yes_png");
pub const BOY: [Picture; 2] = [content("button_boy_png"), content("button_boy_active_png")];
pub const GIRL: [Picture; 2] = [content("button_girl_png"), content("button_girl_active_png")];
pub const CLOUDS_RIGHT: [Picture; 4] = [content("c1_1_png"), content("c1_2_png"), content("c1_3_png"), content("c1_4_png")];
pub const CLOUDS_LEFT: [Picture; 4] = [content("c2_1_png"), content("c2_2_png"), content("c2_3_png"), content("c2_4_png")];
pub const CLOUDS_DOWN: [Picture; 4] = [content("c3_1_png"), content("c3_2_png"), content("c3_3_png"), content("c3_4_png")];
pub const CLOUDS_ALT: [Picture; 4] = [content("c4_1_png"), content("c4_2_png"), content("c4_3_png"), content("c4_4_png")];
pub const FIELD: Picture = loader("input_field_hitch_png", "onboarding_field");
pub const FIELD_ERROR: Picture = loader("input_error_hitch_png", "onboarding_field_error");
pub const BALLOON: Picture = loader("block_dark_base_png", "onboarding_balloon");
pub const DICE: Picture = loader("rnd_button_png", "onboarding_dice");
pub const CHIP: Picture = loader("button_color_inside_png", "onboarding_chip");
pub const CHIP_FRAMES: [Picture; 3] = [
    loader("button_coloritem_png", "onboarding_chip_plain"),
    loader("color_chip_round_press_png", "onboarding_chip_hover"),
    loader("color_chip_round_selected_png", "onboarding_chip_selected"),
];
pub const ROUND: Picture = loader("button_round_png", "onboarding_round");
pub const ROUND_OVER: Picture = loader("button_round_over_png", "onboarding_round_over");
pub const ROUND_PRESSED: Picture = loader("button_round_pressed_png", "onboarding_round_pressed");
pub const ROUND_EDITED: Picture = loader("button_grid_currently_active_png", "onboarding_round_edited");
pub const GREEN: Picture = loader("button_green_png", "onboarding_green");
pub const GREEN_OVER: Picture = loader("button_green_rollover_png", "onboarding_green_over");
pub const GREEN_PRESSED: Picture = loader("button_green_pressed_png", "onboarding_green_pressed");

fn needed() -> impl Iterator<Item = Picture> {
    let single = [
        LOGO,
        TILE,
        HALO,
        GLOW,
        NAME_OK,
        NAME_ALERT,
        ALERT_BOX,
        ROOM_CHOSEN,
        FIELD,
        FIELD_ERROR,
        BALLOON,
        DICE,
        CHIP,
        ROUND,
        ROUND_OVER,
        ROUND_PRESSED,
        ROUND_EDITED,
        GREEN,
        GREEN_OVER,
        GREEN_PRESSED,
    ];
    let clouds = [CLOUDS_RIGHT, CLOUDS_LEFT, CLOUDS_DOWN, CLOUDS_ALT].into_iter().flatten();
    single.into_iter().chain(CHIP_FRAMES).chain(BOY).chain(GIRL).chain(clouds)
}

pub struct Loaded {
    bundle: Bundle,
    pub halo: Rgba,
    pub tile: Rgba,
}

async fn picture(http: &Http, url: Option<String>) -> Result<Rgba, String> {
    let bytes = http.get(&url.ok_or("a picture is missing")?).await.map_err(|e| e.to_string())?;
    decode_png_premultiplied(&bytes).map_err(|e| e.to_string())
}

pub fn load(http: Http, root: String, ui: &UiContent) -> Receiver<Result<Loaded, String>> {
    let (tx, rx) = bounded(1);
    let (halo, tile) = (ui.url(HALO.entry), ui.url(TILE.entry));
    task::spawn("onboarding", async move || {
        let load = async || {
            let bundle = Bundle::load(&http, &root, LOADER_UI).await?;
            Ok(Loaded { bundle, halo: picture(&http, halo).await?, tile: picture(&http, tile).await? })
        };
        if tx.send(load().await).is_err() {
            log::debug!("onboarding: closed before its pictures arrived");
        }
    });
    rx
}

impl Loaded {
    pub fn request(&self, assets: &mut AssetStore, ui: &UiContent) -> bool {
        let mut ready = true;
        for picture in needed() {
            let url = || match picture.source {
                Source::Content => ui.url(picture.entry),
                Source::Loader => self.bundle.url(picture.entry),
            };
            ready &= assets.image(picture.key, url).is_some();
        }
        ready
    }
}

impl Picture {
    pub fn texture(self, assets: &AssetStore) -> Option<TexRect> {
        assets.peek_image(self.key)
    }
}
