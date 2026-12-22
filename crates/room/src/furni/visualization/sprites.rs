use std::fmt::Write;

use assets::furni::{FurniModel, Ink, SizeData};
use assets::library::{AssetFrame, Library};

use super::special::Special;
use super::thumbnail::ThumbnailSlot;
use super::{FurniVisualization, LAYER_NAMES, THUMBNAIL_TAG};
use crate::animation::{size_data, size_value};
use crate::furni::badge;
use crate::furni::behaviour::Behaviour;
use crate::furni::branding::{BRANDED_IMAGE_TAG, Branding};
use crate::furni::mannequin::AVATAR_TAG;
use crate::furni::shore::SHORE_TAG;
use crate::furni::{Layer, SpriteTag, Z_MULTIPLIER};

const SHADOW_ALPHA: u8 = 48;
const INVISIBLE_TAG: &str = "invisible";
const BADGE_TAG: &str = "BADGE";

impl FurniVisualization {
    pub(super) fn update_sprites(&mut self, kind: &str, library: &Library, model: &FurniModel, scale: i32, full: bool, changed: u64) {
        let Some(size) = size_data(model, scale) else {
            self.slots.clear();
            self.layers.clear();
            return;
        };
        let size_value = size_value(model, scale);
        let count = size.layer_count().min(LAYER_NAMES.len());
        if self.slots.len() != count + 1 {
            self.slots.clear();
            self.slots.resize(count + 1, None);
        }
        self.lifted = (0..count).find_map(|layer| Some((layer, self.particles.sprite_offset(model, layer)?)));
        for layer in 0..count {
            if full || (layer < 64 && changed & (1 << layer) != 0) {
                self.slots[layer] = self.sprite(kind, library, size, scale, size_value, layer);
            }
        }
        if full {
            let drop = (self.lift * f64::from(scale) / 2.0).ceil() as i32;
            self.slots[count] = self.shadow(kind, library, size_value, count).map(|shadow| Layer { y: shadow.y + drop, ..shadow });
        }
        self.layers.clear();
        let (sprites, shadow) = self.slots.split_at(count);
        self.layers
            .extend(sprites.iter().enumerate().filter(|&(layer, _)| !self.particles.hides(model, layer)).filter_map(|(_, sprite)| *sprite));
        self.particles.draw(model, library, sprites, &mut self.layers);
        self.layers.extend(shadow.iter().flatten());
    }

    pub(super) fn asset_name(&mut self, kind: &str, size_value: i32, letter: &str, frame: i32) {
        self.name.clear();
        let _ = if size_value == 1 {
            write!(self.name, "{kind}_icon_{letter}")
        } else {
            write!(self.name, "{kind}_{size_value}_{letter}_{}_{frame}", self.direction)
        };
    }

    fn branded_asset(&self, tag: &str, size_value: i32) -> Option<AssetFrame> {
        if tag != BRANDED_IMAGE_TAG || !self.branding.ready() {
            return None;
        }
        let (w, h) = self.branding.image_size(size_value)?;
        Some(AssetFrame { x: 0, y: 0, w: w as u16, h: h as u16, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false })
    }

    fn offsets(&self, behaviour: Behaviour, data: &assets::furni::Layer, layer: usize, scale: i32, size_value: i32) -> (f64, f64, f64) {
        let (fx, fy) = if behaviour.is_animated() { self.animation.frame(layer).map_or((0, 0), |f| (f.x, f.y)) } else { (0, 0) };
        let (mut x, mut y) = ((data.x as i32 + fx) as f64, (data.y as i32 + fy) as f64);
        let mut z = data.depth as f64;
        if let Behaviour::Branding { background } = behaviour {
            let [ox, oy, oz] = self.branding.offset();
            if background {
                if let Some((dx, dy)) =
                    self.branding.directional_offset(if self.offsets_by_scale { scale } else { size_value }, self.direction)
                {
                    (x, y) = (dx, dy);
                }
                x += Branding::scaled(ox, scale);
                y += Branding::scaled(oy, scale);
            } else {
                x += ox as f64;
                y += oy as f64;
            }
            z -= oz as f64;
        }
        match &self.special {
            Special::Planets(planets) => {
                if let Some(at) = planets.offset(layer) {
                    (x, y, z) = at.into();
                }
            }
            Special::Beams(beams) => {
                if let Some(at) = beams.offset(layer) {
                    (x, y) = at;
                }
            }
            _ => {}
        }
        if let Some((_, lift)) = self.lifted.filter(|(lifted, _)| *lifted == layer) {
            y = lift;
        }
        (x, y, z)
    }

    fn sprite(&mut self, kind: &str, library: &Library, size: &SizeData, scale: i32, size_value: i32, layer: usize) -> Option<Layer> {
        let behaviour = self.behaviour?;
        let data = size.layer(self.direction as u16, layer)?;
        let tag = data.tag.as_deref().unwrap_or("");
        let frame = self.frame_number(behaviour, tag, layer);
        let branded = self.branded_asset(tag, size_value);
        let displayed = match &self.special {
            Special::Badge(display) if tag == BADGE_TAG && !display.is_loaded() => return None,
            Special::Badge(display) if tag == BADGE_TAG => Some(display.shows(self.look.state)),
            _ => None,
        };
        let badge = tag == BADGE_TAG && (self.data.guild.is_some() || displayed == Some(true));
        let avatar = self.avatar_image.filter(|_| tag == AVATAR_TAG && self.outfit.is_some());
        let image = |w: u16, h: u16| AssetFrame { x: 0, y: 0, w, h, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false };
        let asset = if let Some(asset) = branded {
            asset
        } else if badge {
            let (w, h) = self.guild_badge_image.unwrap_or((0, 0));
            image(w as u16, h as u16)
        } else if let Some((w, h)) = avatar {
            image(w, h)
        } else {
            let letter = LAYER_NAMES[layer] as char;
            let mut buf = [0u8; 4];
            self.asset_name(kind, size_value, letter.encode_utf8(&mut buf), frame);
            *library.asset(&self.name)?
        };
        let (ax, ay) = asset.draw_offset();
        let mut asset = asset;
        let mut pictured = false;
        if self.photo && tag == THUMBNAIL_TAG {
            self.thumbnail_slot = Some(ThumbnailSlot { direction: self.direction, width: asset.w, height: asset.h });
            if let Some((w, h)) = self.thumbnail {
                pictured = true;
                asset = AssetFrame { x: 0, y: 0, w, h, flip_h: false, flip_v: false, uses_palette: false, ..asset };
            }
        }
        let (mut ox, mut oy, z) = self.offsets(behaviour, data, layer, scale, size_value);
        if let Some((w, h)) = avatar {
            (ox, oy) = (-f64::from(w / 2), -f64::from(h));
        }
        if let (Some(_), Some(size)) = (displayed, self.guild_badge_image) {
            let (dx, dy) = badge::centred(kind, scale, self.direction, size);
            (ox, oy) = (ox + dx, oy + dy);
        }
        let base = if behaviour.hides(tag, self.look.state, &self.data) { 0 } else { data.alpha };
        let mut alpha = self.wired.layer_alpha(base);
        let shore = tag == SHORE_TAG && size_value != 1 && self.composed && matches!(self.special, Special::Shore(_));
        if shore {
            self.shore()?;
            asset = AssetFrame { x: 0, y: 0, flip_h: false, flip_v: false, ..asset };
        }
        let mut ignore_mouse =
            shore || data.ignore_mouse || matches!(behaviour, Behaviour::Branding { background: true }) || self.wired.click_through;
        if self.data.invisible_hidden && tag == INVISIBLE_TAG {
            alpha = 0;
            ignore_mouse = true;
        }
        Some(Layer {
            frame: asset,
            x: (ax as f64 + ox + 0.5).floor() as i32,
            y: (ay as f64 + oy + 0.5).floor() as i32,
            relative_depth: (z - layer as f64 * 0.001) * Z_MULTIPLIER,
            alpha,
            color: behaviour.color(tag, &self.data).unwrap_or_else(|| size.color(self.look.color_id, layer)),
            ink: data.ink,
            ignore_mouse,
            external: branded.is_some() || badge || pictured || avatar.is_some() || shore,
            shadow: false,
            tag: SpriteTag::of(tag),
        })
    }

    fn shadow(&mut self, kind: &str, library: &Library, size_value: i32, index: usize) -> Option<Layer> {
        let behaviour = self.behaviour?;
        let frame = self.frame_number(behaviour, "", index);
        self.asset_name(kind, size_value, "sd", frame);
        let asset = *library.asset(&self.name)?;
        let (ax, ay) = asset.draw_offset();
        Some(Layer {
            frame: asset,
            x: ax,
            y: ay,
            relative_depth: Z_MULTIPLIER,
            alpha: self.wired.layer_alpha(SHADOW_ALPHA),
            color: 0xFFFFFF,
            ink: Ink::Normal,
            ignore_mouse: true,
            external: false,
            shadow: true,
            tag: SpriteTag::Plain,
        })
    }
}
