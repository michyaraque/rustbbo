use assets::library::Library;

use super::{DEFAULT_ANIMATION, LAYER_NAMES, THUMBNAIL_TAG};
use crate::animation::size_data;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailSlot {
    pub direction: i32,
    pub width: u16,
    pub height: u16,
}

pub fn thumbnail_slot(kind: &str, library: &Library, scale: i32, direction_degrees: i32) -> Option<ThumbnailSlot> {
    let size = size_data(library.furni.as_ref()?, scale)?;
    let direction = size.direction(direction_degrees);
    let tagged = |&layer: &usize| size.layer(direction, layer).is_some_and(|l| l.tag.as_deref() == Some(THUMBNAIL_TAG));
    let layer = (0..size.layer_count().min(LAYER_NAMES.len())).find(tagged)?;
    let asset = library.asset(&format!("{kind}_{scale}_{}_{direction}_{DEFAULT_ANIMATION}", LAYER_NAMES[layer] as char))?;
    Some(ThumbnailSlot { direction: i32::from(direction), width: asset.w, height: asset.h })
}

pub fn view_direction(library: &Library, scale: i32, direction_degrees: i32) -> Option<i32> {
    size_data(library.furni.as_ref()?, scale).map(|size| i32::from(size.direction(direction_degrees)))
}
