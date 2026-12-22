use ahash::AHashMap;
use assets::fetch::Http;
use assets::gamedata::Variables;
use assets::image::Rgba;
use crossbeam_channel::{Receiver, bounded};
use platform::task;

use super::localization::DEFAULT;
use crate::content::{Bundle, load_fonts};
use crate::engine::text::FontFace;

pub struct Art {
    pub bundle: &'static str,
    pub entry: &'static str,
    pub key: &'static str,
}

const LOADER_UI: &str = "loader-ui";
const AIR: &str = "air";
const LOCALIZATION: &str = "localization-com";
const CONFIGURATION: &str = "configuration-com";
const COMMON_CONFIGURATION: &str = "common_configuration";

const fn loader(entry: &'static str, key: &'static str) -> Art {
    Art { bundle: LOADER_UI, entry, key }
}

pub const LOGO: Art = Art { bundle: AIR, entry: "logo_new_png", key: "login_flow_logo" };
pub const TILE: Art = Art { bundle: AIR, entry: "hitchTile_png", key: "login_flow_tile" };
pub const INPUT_FIELD: Art = loader("input_field_hitch_png", "login_flow_input_field");
pub const GREEN: [Art; 4] = [
    loader("button_green_png", "login_flow_green"),
    loader("button_green_pressed_png", "login_flow_green_pressed"),
    loader("button_green_rollover_png", "login_flow_green_rollover"),
    loader("button_green_inactive_png", "login_flow_green_inactive"),
];

pub const RED: [Art; 4] = [
    loader("button_red_png", "login_flow_red"),
    loader("button_red_pressed_png", "login_flow_red_pressed"),
    loader("button_red_rollover_png", "login_flow_red_rollover"),
    loader("button_red_inactive_png", "login_flow_red_inactive"),
];

const fn flag(entry: &'static str, key: &'static str) -> Art {
    Art { bundle: AIR, entry, key }
}

pub const SELECTED_FLAG: Art = flag("flags_icon_selected_png", "login_flow_flag_selected");
pub const FLAGS: [Art; 10] = [
    flag("flag_icons_en_png", "login_flow_flag_en"),
    flag("flag_icons_pt_png", "login_flow_flag_pt"),
    flag("flag_icons_de_png", "login_flow_flag_de"),
    flag("flag_icons_es_png", "login_flow_flag_es"),
    flag("flag_icons_fi_png", "login_flow_flag_fi"),
    flag("flag_icons_fr_png", "login_flow_flag_fr"),
    flag("flag_icons_it_png", "login_flow_flag_it"),
    flag("flag_icons_nl_png", "login_flow_flag_nl"),
    flag("flag_icons_tr_png", "login_flow_flag_tr"),
    flag("flag_icons_dev_png", "login_flow_flag_dev"),
];

pub struct Loaded {
    pub fonts: Vec<(FontFace, text::Font)>,
    pub images: Vec<(&'static str, Rgba)>,
    pub localizations: AHashMap<Box<str>, String>,
    pub configuration: Variables,
    pub flags: Vec<(&'static str, String)>,
}

pub fn start(http: Http, root: String) -> Receiver<Result<Loaded, String>> {
    let (tx, rx) = bounded(1);
    task::spawn("login-flow", async move || {
        let _ = tx.send(load(&http, &root).await);
    });
    rx
}

fn art() -> impl Iterator<Item = &'static Art> {
    [&LOGO, &TILE, &INPUT_FIELD].into_iter().chain(&GREEN).chain(&RED)
}

async fn load(http: &Http, root: &str) -> Result<Loaded, String> {
    let fonts = load_fonts(http, root).await?;
    let mut bundles: AHashMap<&str, Bundle> = AHashMap::new();
    for name in [LOADER_UI, AIR, LOCALIZATION, CONFIGURATION] {
        bundles.insert(name, Bundle::load(http, root, name).await?);
    }
    let mut images = Vec::new();
    for art in art() {
        let url = bundles[art.bundle].url(art.entry).ok_or_else(|| format!("{} missing from {}", art.entry, art.bundle))?;
        let bytes = http.get(&url).await.map_err(|e| e.to_string())?;
        images.push((art.key, assets::image::decode_png_premultiplied(&bytes).map_err(|e| format!("{}: {e}", art.entry))?));
    }
    let air = &bundles[AIR];
    let flags = FLAGS.iter().chain([&SELECTED_FLAG]).filter_map(|flag| Some((flag.key, air.url(flag.entry)?))).collect();
    let localization = &bundles[LOCALIZATION];
    let mut localizations = AHashMap::new();
    for name in localization.files().keys().filter(|n| n.starts_with(DEFAULT)) {
        localizations.insert(name.clone(), localization.text(http, name).await?);
    }
    let configuration = Variables::parse(&bundles[CONFIGURATION].text(http, COMMON_CONFIGURATION).await?);
    Ok(Loaded { fonts, images, localizations, configuration, flags })
}
