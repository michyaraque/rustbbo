use render::TexRect;
use room::furni::FurniVisualization;

use crate::engine::assets::AssetStore;
use crate::host::{Ctx, Event};
use crate::session::social::Social;

const KEY_PREFIX: &str = "group_badge:";
const SMALL_SUFFIX: &str = "_32";
const HALF_SUFFIX: &str = "#half";

pub fn key(code: &str) -> String {
    format!("{KEY_PREFIX}{code}")
}

pub fn code_of(key: &str) -> Option<&str> {
    key.strip_prefix(KEY_PREFIX).map(|code| code.strip_suffix(SMALL_SUFFIX).unwrap_or(code))
}

pub fn small_key(key: &str) -> String {
    format!("{key}{SMALL_SUFFIX}")
}

fn is_url(key: &str) -> bool {
    key.starts_with("http://") || key.starts_with("https://")
}

fn half_url(key: &str) -> String {
    format!("{key}{HALF_SUFFIX}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeAsset {
    key: String,
    small: String,
}

impl BadgeAsset {
    pub fn new(key: String) -> Self {
        let small = if is_url(&key) { half_url(&key) } else { small_key(&key) };
        Self { key, small }
    }

    pub fn key(&self) -> &str {
        &self.key
    }
}

pub fn ensure(ctx: &mut Ctx, code: &str) {
    if code.is_empty() {
        return;
    }
    let state = &mut *ctx.state;
    if let Some(BadgeAsset { key, small }) = state.social.group_badge_assets.get(code) {
        if is_url(key) {
            state.assets.request_image(key, || Some(key.clone()));
            state.assets.request_half_image(small, || Some(key.clone()));
        }
        if state.assets.peek_image(key).is_some() && state.assets.peek_image(small).is_some() {
            return;
        }
    }
    ctx.emit(Event::GroupBadgeImage { code: code.to_string() });
}

pub fn image_for(assets: &AssetStore, social: &Social, code: &str, small: bool) -> Option<TexRect> {
    let asset = social.group_badge_assets.get(code)?;
    assets.peek_image(if small { &asset.small } else { &asset.key })
}

pub fn furni_image(assets: &mut AssetStore, social: &Social, visual: &mut FurniVisualization) -> Option<TexRect> {
    let small = visual.size_value() == 32;
    let code = visual.guild().map(|guild| &*guild.badge);
    let image = code.filter(|code| !code.is_empty()).and_then(|code| image_for(assets, social, code, small));
    visual.set_guild_badge_image(image.map(|image| (image.w as u32, image.h as u32)));
    image
}
