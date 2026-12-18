use std::rc::Rc;

use proto::messages::fx_extra;

use super::assets::{FxAssets, icon_asset_name};
use super::bitmap::Bitmap;
use super::color::Extra;

pub const BAR_ICON_OVERLAP_PX: i32 = 5;
pub const BAR_ICON_CONTENT_Y_OFFSET_PX: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconAlignment {
    Left,
    Right,
    Double,
}

impl IconAlignment {
    pub fn resolve(extra: &Extra) -> Self {
        match fx_extra(extra, "icon_alignment") {
            Some("right") => Self::Right,
            Some("double") => Self::Double,
            _ => Self::Left,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfiguredIcon {
    pub bitmap: Rc<Bitmap>,
    pub offset_x: i32,
    pub offset_y: i32,
}

impl ConfiguredIcon {
    pub fn resolve(assets: &FxAssets, extra: &Extra) -> Result<Option<Self>, String> {
        let Some(name) = fx_extra(extra, "icon").filter(|n| !n.is_empty()) else { return Ok(None) };
        let asset = icon_asset_name(name);
        let bitmap = assets.bitmap(&asset).ok_or_else(|| format!("Missing Variable FX icon layer '{asset}'."))?;
        let offset = assets.icon_offset(name);
        Ok(Some(Self { bitmap, offset_x: offset.x, offset_y: offset.y }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconPlacement {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IconOverlayLayout {
    pub content_x: i32,
    pub content_y: i32,
    pub frame_width: i32,
    pub frame_height: i32,
    pub has_icon: bool,
    pub placements: Vec<IconPlacement>,
    pub icon_x: i32,
    pub icon_y: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct OverlayInput {
    pub alignment: IconAlignment,
    pub content_width: i32,
    pub content_height: i32,
    pub content_y_offset: i32,
    pub icon_width: i32,
    pub icon_height: i32,
    pub icon_offset_x: i32,
    pub icon_offset_y: i32,
    pub overlap: i32,
}

impl IconOverlayLayout {
    pub fn resolve(input: OverlayInput) -> Self {
        let r = input.content_width.max(0);
        let a = input.content_height.max(0);
        let s = input.icon_width.max(0);
        let o = input.icon_height.max(0);
        let d = input.overlap;
        let mut out = Self { has_icon: s > 0 && o > 0, ..Self::default() };
        if !out.has_icon {
            out.frame_height = a;
            out.frame_width = r;
            return out;
        }
        let shifted = (s - d).max(0);
        let u = if input.alignment == IconAlignment::Right { 0 } else { shifted };
        let p = a.max(o);
        let m = ((p - a) / 2 + input.content_y_offset).max(0);
        let v = (p - o) / 2 + input.icon_offset_y;
        let left = IconPlacement { x: input.icon_offset_x, y: v };
        let right = IconPlacement { x: u + r - d - input.icon_offset_x, y: v };
        let placements = match input.alignment {
            IconAlignment::Right => vec![right],
            IconAlignment::Double => vec![left, right],
            IconAlignment::Left => vec![left],
        };
        let min_x = placements.iter().map(|p| p.x).min().unwrap_or(0);
        let min_y = placements.iter().map(|p| p.y).min().unwrap_or(0);
        let shift_x = (-u.min(min_x)).max(0);
        let shift_y = (-m.min(min_y)).max(0);
        out.content_x = u + shift_x;
        out.content_y = m + shift_y;
        out.placements = placements.iter().map(|p| IconPlacement { x: p.x + shift_x, y: p.y + shift_y }).collect();
        out.icon_x = out.placements[0].x;
        out.icon_y = out.placements[0].y;
        let bottom = out.placements.iter().map(|p| p.y + o).max().unwrap_or(0).max(0);
        let right_edge = out.placements.iter().map(|p| p.x + s).max().unwrap_or(0).max(0);
        out.frame_height = (out.content_y + a).max(bottom);
        out.frame_width = (out.content_x + r).max(right_edge);
        out
    }

    pub fn for_bar(width: i32, height: i32, icon: Option<&ConfiguredIcon>, alignment: IconAlignment, content_y_offset: i32) -> Self {
        Self::resolve(OverlayInput {
            alignment,
            content_width: width,
            content_height: height,
            content_y_offset,
            icon_width: icon.map_or(0, |i| i.bitmap.width),
            icon_height: icon.map_or(0, |i| i.bitmap.height),
            icon_offset_x: icon.map_or(0, |i| i.offset_x),
            icon_offset_y: icon.map_or(0, |i| i.offset_y),
            overlap: BAR_ICON_OVERLAP_PX,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(alignment: IconAlignment) -> OverlayInput {
        OverlayInput {
            alignment,
            content_width: 61,
            content_height: 11,
            content_y_offset: 2,
            icon_width: 15,
            icon_height: 15,
            icon_offset_x: 2,
            icon_offset_y: 1,
            overlap: 5,
        }
    }

    #[test]
    fn left_icon_pushes_the_content_right() {
        let l = IconOverlayLayout::resolve(input(IconAlignment::Left));
        assert_eq!((l.content_x, l.content_y, l.icon_x, l.icon_y), (10, 4, 2, 1));
        assert_eq!((l.frame_width, l.frame_height), (71, 16));
    }

    #[test]
    fn double_icons_sit_on_both_ends() {
        let l = IconOverlayLayout::resolve(input(IconAlignment::Double));
        assert_eq!(l.placements, vec![IconPlacement { x: 2, y: 1 }, IconPlacement { x: 64, y: 1 }]);
        assert_eq!(l.frame_width, 79);
    }

    #[test]
    fn no_icon_keeps_the_content_size() {
        let mut i = input(IconAlignment::Left);
        i.icon_width = 0;
        let l = IconOverlayLayout::resolve(i);
        assert_eq!((l.frame_width, l.frame_height, l.content_x), (61, 11, 0));
    }
}
