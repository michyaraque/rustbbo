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

pub fn ensure(ctx: &mut Ctx, code: &str) {
    if code.is_empty() {
        return;
    }
    if let Some(key) = ctx.state.social.group_badge_assets.get(code).cloned() {
        if is_url(&key) {
            ctx.state.assets.request_image(&key, || Some(key.clone()));
            let half = half_url(&key);
            ctx.state.assets.request_half_image(&half, || Some(key.clone()));
            if ctx.state.assets.peek_image(&key).is_some() && ctx.state.assets.peek_image(&half).is_some() {
                return;
            }
        } else if ctx.state.assets.peek_image(&key).is_some() && ctx.state.assets.peek_image(&small_key(&key)).is_some() {
            return;
        }
    }
    ctx.emit(Event::GroupBadgeImage { code: code.to_string() });
}

pub fn image_for(assets: &AssetStore, social: &Social, code: &str, small: bool) -> Option<TexRect> {
    let key = social.group_badge_assets.get(code)?;
    if small {
        if is_url(key) { assets.peek_image(&half_url(key)) } else { assets.peek_image(&small_key(key)) }
    } else {
        assets.peek_image(key)
    }
}

pub fn furni_image(assets: &mut AssetStore, social: &Social, visual: &mut FurniVisualization) -> Option<TexRect> {
    let code = visual.guild().map(|guild| guild.badge.clone());
    let small = visual.size_value() == 32;
    let image = code.as_deref().filter(|code| !code.is_empty()).and_then(|code| image_for(assets, social, code, small));
    visual.set_guild_badge_image(image.map(|image| (image.w as u32, image.h as u32)));
    image
}
