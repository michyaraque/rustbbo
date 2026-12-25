use assets::furni::{FurniModel, Visualization};
use assets::library::Margin;
use proto::messages::PictureSprite;
use render::{Blend, Quad};
use room::furni::Layer;

use super::{Area, Found};
use crate::engine::assets::SpriteOrigin;
use crate::host::{Boot, State};
use crate::imaging::group_badge::code_of;
use crate::scene::capture::{PaintedPhoto, RoomShot};

const AVATAR_BODY: &str = "hh_human_body";
const SHADOWS: [&str; 2] = ["h_std_sd_1_0_0", "sh_std_sd_1_0_0"];
const TILE_CURSOR: &str = "tile_cursor_";
const PALETTE_MARK: char = '@';
const BADGE_URL: &str = "group.badge.url";
const IMAGER_DATA: &str = "%imagerdata%";
const HALF_SUFFIX: &str = "#half";
const SIZES: [&str; 2] = ["64", "32"];
const FRAMES_PER_POSTURE: i32 = 100;
const HALF_TURN: i32 = 4;
const SKEW: f64 = 0.5;

struct Named {
    name: String,
    palette_source: Option<String>,
    posture: Option<String>,
    average: Option<u32>,
    margin: Margin,
}

impl Named {
    fn plain(name: impl Into<String>) -> Self {
        Self { name: name.into(), palette_source: None, posture: None, average: None, margin: Margin::default() }
    }
}

fn posture_of(model: Option<&FurniModel>, name: &str) -> Option<String> {
    let mut pieces = name.split('_').skip_while(|piece| !SIZES.contains(piece));
    let size: u16 = pieces.next()?.parse().ok()?;
    let frame: i32 = pieces.nth(2)?.parse().ok()?;
    let postures = model?.size(size)?.pet.as_ref()?;
    if frame % FRAMES_PER_POSTURE != 0 {
        return None;
    }
    let index = frame / FRAMES_PER_POSTURE;
    postures.posture_for_animation(index, false).or_else(|| postures.gesture_for_animation_id(index)).map(str::to_string)
}

fn library_sprite(state: &State, boot: &Boot, key: &str, name: &str) -> Option<Named> {
    let map = &boot.content.avatar.map;
    let of_avatar = map.find(key).is_some() && !(key == AVATAR_BODY && SHADOWS.contains(&name));
    if of_avatar || name.starts_with(TILE_CURSOR) {
        return None;
    }
    let library = &state.assets.peek(key)?.library;
    let (model, margin) = (library.furni.as_ref(), library.margin(name));
    match model.map(|m| m.visualization) {
        Some(Visualization::ExternalImage) => None,
        Some(Visualization::Pet) => Some(Named { posture: posture_of(model, name), margin, ..Named::plain(name) }),
        _ => Some(Named { margin, ..Named::plain(name) }),
    }
}

fn image_sprite(state: &State, boot: &Boot, key: &str, at: (u16, u16), size: (u16, u16), average: u32) -> Option<Named> {
    if key.starts_with("http") {
        return Some(Named::plain(key.trim_end_matches(HALF_SUFFIX)));
    }
    if let Some(code) = code_of(key) {
        let template = boot.gamedata.variables.get(BADGE_URL).unwrap_or_default();
        return Some(Named { average: Some(average), ..Named::plain(template.replace(IMAGER_DATA, code)) });
    }
    let (library, palette) = key.rsplit_once(PALETTE_MARK)?;
    let loaded = state.assets.peek(library)?;
    let name = loaded.library.image_name(at, size)?;
    Some(Named {
        palette_source: loaded.library.palette(palette).map(|p| p.source.to_string()),
        posture: posture_of(loaded.library.furni.as_ref(), name),
        margin: loaded.library.margin(name),
        ..Named::plain(name)
    })
}

fn visible_alpha(alpha: u8) -> Option<u8> {
    (alpha != 0 && alpha != u8::MAX).then_some(alpha)
}

fn sized(name: &str, size: i32) -> Option<i32> {
    name.starts_with("http").then_some(size)
}

fn placed(quad: &Quad, z: f64, named: Named, area: &Area) -> Found {
    let (width, height) = (i32::from(quad.tex.w), i32::from(quad.tex.h));
    let is_mirrored = quad.repeat[0] < 0.0;
    let margin = if is_mirrored { named.margin.mirrored() } else { named.margin };
    let ((x, y), size) = margin.around(area.local(quad.origin[0], quad.origin[1]), (width, height));
    let [r, g, b, alpha] = quad.color;
    let sprite = PictureSprite {
        x,
        y,
        z,
        palette_source_name: named.palette_source.filter(|source| !source.is_empty()),
        alpha: visible_alpha((f32::from(alpha) * quad.opacity) as u8),
        flip_h: is_mirrored.then_some(true),
        color: Some(named.average.unwrap_or(u32::from_be_bytes([0, r, g, b]))),
        blend_mode: (quad.blend == Blend::Add).then_some("add"),
        width: sized(&named.name, width),
        height: sized(&named.name, height),
        posture: named.posture,
        name: named.name,
        ..Default::default()
    };
    Found { sprite, size }
}

fn photo_sprite(photo: &PaintedPhoto, layer: &Layer, area: &Area) -> Found {
    let (width, height) = (i32::from(layer.frame.w), i32::from(layer.frame.h));
    let (x, y) = area.local(photo.at[0] + layer.x as f32, photo.at[1] + layer.y as f32);
    let sprite = PictureSprite {
        x,
        y,
        z: photo.depth + layer.relative_depth,
        alpha: visible_alpha(layer.alpha),
        flip_h: layer.frame.flip_h.then_some(true),
        skew: layer.external.then_some(if photo.direction % HALF_TURN == 0 { -SKEW } else { SKEW }),
        frame: layer.external.then_some(true),
        color: Some(if layer.external { photo.average } else { layer.color }),
        width: sized(&photo.url, width),
        height: sized(&photo.url, height),
        name: photo.url.clone(),
        ..Default::default()
    };
    Found { sprite, size: (width, height) }
}

pub(super) fn found(shot: &RoomShot, state: &State, boot: &Boot, area: &Area) -> Vec<Found> {
    let mut out = Vec::with_capacity(shot.sprites.len());
    for (z, quad) in &shot.sprites {
        let named = match state.assets.origin_of(quad.tex) {
            Some(SpriteOrigin::Library { key, name }) => library_sprite(state, boot, key, name),
            Some(SpriteOrigin::Image { key, at, average }) => image_sprite(state, boot, key, at, (quad.tex.w, quad.tex.h), average),
            None => None,
        };
        let Some(named) = named else { continue };
        let of_avatar = SHADOWS.contains(&named.name.as_str());
        let found = placed(quad, *z, named, area);
        if of_avatar {
            let sprite = PictureSprite { color: None, ..found.sprite.clone() };
            out.push(Found { sprite, size: found.size });
        }
        out.push(found);
    }
    for photo in &shot.painted.photos {
        out.extend(photo.layers.iter().map(|layer| photo_sprite(photo, layer, area)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_translucent_sprites_describe_their_alpha() {
        assert_eq!([0, 48, 255].map(visible_alpha), [None, Some(48), None]);
        assert_eq!(sized("https://example.test/a.png", 40), Some(40));
        assert_eq!(sized("chair_64_a_0_0", 40), None);
    }
}
