use std::sync::Arc;

use ahash::AHashMap;
use glam::DVec3;

use super::Bitmap;

pub const DOOR: &str = "door";

#[derive(Debug, Default)]
pub struct PlaneMasks(AHashMap<Box<str>, Vec<(u16, Vec<Bitmap>)>>);

impl PlaneMasks {
    pub(super) fn add_size(&mut self, id: &str, size: u16) {
        let sizes = self.0.entry(id.into()).or_default();
        if !sizes.iter().any(|(known, _)| *known == size) {
            sizes.push((size, Vec::new()));
            sizes.sort_by_key(|(size, _)| *size);
        }
    }

    pub(super) fn add_bitmap(&mut self, id: &str, size: u16, bitmap: Bitmap) {
        if let Some((_, bitmaps)) = self.0.get_mut(id).and_then(|sizes| sizes.iter_mut().find(|(known, _)| *known == size)) {
            bitmaps.push(bitmap);
        }
    }

    pub fn asset(&self, id: &str, size: u16, normal: DVec3) -> Option<&Arc<str>> {
        let bitmaps = super::nearest_size(self.0.get(id)?, size)?;
        bitmaps.iter().find(|bitmap| bitmap.range.contains(normal)).map(|bitmap| &bitmap.asset)
    }
}
