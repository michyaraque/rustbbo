use std::hash::{Hash, Hasher};
use std::sync::Arc;

use ahash::AHasher;
use glam::DVec3;
use render::{ComposeKind, Quad, TexRect};
use room::geometry::RoomGeometry;
use room::materials::{Area, DOOR, MissingTexture, Piece, PlaneTexture};
use room::planes::{PlaneData, PlaneKind};
use room::scene::{PlaneShape, plane_shape, texture_size};

use super::RoomView;
use crate::content::ClientContent;
use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};
use crate::scene::painter::{Painter, PlaneFill, multiply};

const SAME_PLANE: f64 = 0.01;
const WHITE: u32 = 0xFF_FF_FF;

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub item: i32,
    pub mask: Arc<str>,
    pub location: DVec3,
}

struct Mask {
    texture: TexRect,
    flip: bool,
    area: Area,
}

struct Patch {
    shape: PlaneShape,
    image: ImageKey,
    version: u64,
    tex: TexRect,
}

struct Hole {
    plane: usize,
    area: [f32; 4],
}

#[derive(Default)]
pub struct Openings {
    patches: Vec<Patch>,
    holes: Vec<Hole>,
    built: Option<u64>,
    version: u64,
    quads: Vec<Quad>,
    loading: bool,
}

pub struct Sources<'a> {
    pub view: &'a RoomView,
    pub content: &'a ClientContent,
    pub assets: &'a mut AssetStore,
    pub compositions: &'a mut Compositions,
    pub white: TexRect,
}

pub fn opening_area(content: &ClientContent, assets: &mut AssetStore, geometry: &RoomGeometry, mask: &str, facing: DVec3) -> Option<Area> {
    let name = content.materials.masks().asset(mask, geometry.scale() as u16, geometry.coordinate_position(facing))?;
    let asset = content.room_assets.get(name)?;
    let texture = assets.image(&asset.source, || content.room.url(&asset.source)).filter(|image| image.w > 0 && image.h > 0)?;
    let extent = (i32::from(texture.w), i32::from(texture.h));
    let (x, y) = asset.offset(extent);
    Some(Area::new(x, y, extent.0, extent.1))
}

fn image_key(room: i32, patch: usize) -> ImageKey {
    let mut hasher = AHasher::default();
    ("plane", room, patch).hash(&mut hasher);
    ImageKey(hasher.finish())
}

fn fingerprint(view: &RoomView) -> u64 {
    let mut hasher = AHasher::default();
    (view.room_id, view.revision(), &view.wall_type, &view.landscape_type).hash(&mut hasher);
    hasher.finish()
}

pub fn placement(plane: &PlaneData, location: DVec3, (width, height): (i32, i32)) -> Option<(i32, i32)> {
    let from = location - plane.loc;
    if from.dot(plane.normal.normalize_or_zero()).abs() >= SAME_PLANE {
        return None;
    }
    let edge = |size: i32, side: DVec3| (f64::from(size) - f64::from(size) * from.dot(side) / side.length_squared()) as i32;
    Some((edge(width, plane.left), edge(height, plane.right)))
}

fn side_by_side(mut areas: Vec<Area>) -> Vec<Area> {
    areas.sort_unstable_by_key(|area| area.x);
    let mut apart: Vec<Area> = Vec::with_capacity(areas.len());
    for area in areas {
        match apart.last_mut().filter(|last| area.x < last.x + last.width) {
            Some(last) => *last = last.union(area),
            None => apart.push(area),
        }
    }
    apart
}

fn textured(texture: TexRect, flip: bool, area: Area, (u, v): (i32, i32)) -> Quad {
    let (width, height) = (area.width as f32, area.height as f32);
    let (tw, th) = (f32::from(texture.w), f32::from(texture.h));
    let mut quad = Quad::sprite(texture, area.x as f32, area.y as f32, false).scaled(width, height);
    quad.repeat = [width / tw, height / th];
    quad.offset = [u as f32 / tw, v as f32 / th];
    if flip {
        quad.repeat[0] = -quad.repeat[0];
        quad.offset[0] = (-(u as f32 + width) / tw).rem_euclid(1.0);
    }
    quad
}

impl Sources<'_> {
    fn image(&mut self, name: &str) -> Option<TexRect> {
        self.assets.image(name, || self.content.room.url(name)).filter(|image| image.w > 0 && image.h > 0)
    }

    fn mask(
        &mut self,
        id: &str,
        location: DVec3,
        plane: &PlaneData,
        normal: DVec3,
        size: (i32, i32),
    ) -> Result<Option<Mask>, MissingTexture> {
        let Some((x, y)) = placement(plane, location, size) else { return Ok(None) };
        let content = self.content;
        let name = content.materials.masks().asset(id, self.view.geometry.scale() as u16, normal);
        let Some(asset) = name.and_then(|name| content.room_assets.get(name)) else { return Ok(None) };
        let texture = self.image(&asset.source).ok_or(MissingTexture)?;
        let extent = (i32::from(texture.w), i32::from(texture.h));
        let (dx, dy) = asset.offset(extent);
        let area = Area::new(x + dx, y + dy, extent.0, extent.1);
        Ok(area.intersection(Area::new(0, 0, size.0, size.1)).map(|_| Mask { texture, flip: asset.flip, area }))
    }

    fn pieces(&mut self, plane: PlaneTexture) -> Result<Vec<Piece>, MissingTexture> {
        let content = self.content;
        content.materials.pieces(plane, &content.room_assets, |name| self.image(name).map(|image| (i32::from(image.w), i32::from(image.h))))
    }
}

impl Openings {
    pub fn holes(&self, plane: usize) -> impl Iterator<Item = [f32; 4]> {
        self.holes.iter().filter(move |hole| hole.plane == plane).map(|hole| hole.area)
    }

    pub fn update(&mut self, sources: &mut Sources) {
        let fingerprint = fingerprint(sources.view);
        if self.built == Some(fingerprint) && self.is_baked(sources.compositions) {
            return;
        }
        self.patches.clear();
        self.holes.clear();
        self.loading = false;
        if !sources.view.windows().is_empty() {
            self.build(sources);
        }
        self.built = (!self.loading).then_some(fingerprint);
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn is_baked(&mut self, compositions: &mut Compositions) -> bool {
        self.patches.iter_mut().all(|patch| {
            let shown = compositions.shown(patch.image, patch.version);
            shown.map(|tex| patch.tex = tex).is_some()
        })
    }

    fn loaded<T>(&mut self, texture: Result<Option<T>, MissingTexture>) -> Option<T> {
        self.loading |= texture.is_err();
        texture.ok().flatten()
    }

    fn build(&mut self, sources: &mut Sources) {
        let view = sources.view;
        let mut run = 0.0;
        for (index, plane) in view.planes().iter().enumerate() {
            let offset = (run * view.geometry.scale() / 2.0) as i32;
            if plane.kind == PlaneKind::Landscape {
                run += plane.left.length();
            }
            if plane.kind != PlaneKind::Floor
                && let Some(shape) = plane_shape(&view.geometry, index, plane)
            {
                let opened = self.open(sources, plane, &shape, offset);
                self.loading |= opened.is_err();
            }
        }
    }

    fn open(&mut self, sources: &mut Sources, plane: &PlaneData, shape: &PlaneShape, offset: i32) -> Result<(), MissingTexture> {
        let view = sources.view;
        let scale = view.geometry.scale();
        let size = texture_size(plane, scale);
        let whole = Area::new(0, 0, size.0, size.1);
        let normal = view.geometry.coordinate_position(plane.normal.normalize_or_zero());
        let mut masks = Vec::new();
        for window in view.windows() {
            let mask = sources.mask(&window.mask, window.location, plane, normal, size);
            masks.extend(self.loaded(mask));
        }
        if masks.is_empty() {
            return Ok(());
        }
        let landscape = plane.kind == PlaneKind::Landscape;
        let mut areas: Vec<Area> = masks.iter().filter_map(|mask| mask.area.intersection(whole)).collect();
        if landscape {
            masks.clear();
        }
        if let Some(door) = view.door {
            let mask = sources.mask(DOOR, DVec3::new(door.x, door.y, door.z), plane, normal, size);
            if let Some(door) = self.loaded(mask) {
                areas.extend(door.area.intersection(whole).filter(|_| !landscape));
                masks.insert(0, door);
            }
        }
        let texture = PlaneTexture {
            kind: plane.kind,
            type_id: if landscape { &view.landscape_type } else { &view.wall_type },
            scale: scale as u16,
            normal,
            size,
            offset: (offset, 0),
            seed: view.plane_seed(shape.index),
            textured: landscape || (shape.left_len >= 1.0 && shape.right_len >= 1.0),
        };
        let pieces = sources.pieces(texture)?;
        for area in side_by_side(areas) {
            let share = |value: i32, size: i32| value as f32 / size as f32;
            let (right, bottom) = (area.x + area.width, area.y + area.height);
            let hole = [share(area.x, size.0), share(area.y, size.1), share(right, size.0), share(bottom, size.1)];
            let shape = PlaneShape { sort: shape.sort, ..shape.part(hole[0], hole[1], hole[2], hole[3]) };
            let patch = self.patch(sources, &pieces, &masks, area, shape)?;
            self.patches.push(patch);
            self.holes.push(Hole { plane: shape.index, area: hole });
        }
        Ok(())
    }

    fn patch(
        &mut self,
        sources: &mut Sources,
        pieces: &[Piece],
        masks: &[Mask],
        area: Area,
        shape: PlaneShape,
    ) -> Result<Patch, MissingTexture> {
        self.quads.clear();
        for piece in pieces.iter().filter_map(|piece| piece.within(area)) {
            let at = piece.moved(-area.x, -area.y);
            let quad = match &at.texture {
                Some(texture) => textured(sources.image(&texture.source).ok_or(MissingTexture)?, texture.flip, at.area, at.from),
                None => textured(sources.white, false, at.area, (0, 0)),
            };
            self.quads.push(quad.tint(multiply(at.color, shape.color), u8::MAX));
        }
        let content = self.quads.len();
        self.quads.extend(masks.iter().filter(|mask| mask.area.intersection(area).is_some()).map(|mask| {
            let (x, y) = (mask.area.x - area.x, mask.area.y - area.y);
            Quad::sprite(mask.texture, x as f32, y as f32, mask.flip)
        }));
        self.version += 1;
        let (image, version) = (image_key(sources.view.room_id, self.patches.len()), self.version);
        let kind = ComposeKind::Masked { masks: (self.quads.len() - content) as u32 };
        let tex = sources.compositions.request_version(image, version, (area.width as u32, area.height as u32), kind, &self.quads);
        Ok(Patch { shape, image, version, tex })
    }

    pub fn draw(&self, painter: &mut Painter, center: [f32; 2]) {
        for patch in &self.patches {
            let fill = PlaneFill { tex: patch.tex, color: WHITE, repeat: [1.0, 1.0], offset: [0.0, 0.0] };
            painter.plane(&patch.shape, center, fill, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: PlaneData = PlaneData {
        kind: PlaneKind::Wall,
        loc: DVec3::new(0.5, 4.5, 0.0),
        left: DVec3::new(0.0, -4.0, 0.0),
        right: DVec3::new(0.0, 0.0, 3.6),
        normal: DVec3::new(-14.4, 0.0, 0.0),
        secondary: Vec::new(),
    };

    #[test]
    fn windows_only_open_the_wall_they_hang_on() {
        assert_eq!(placement(&WALL, DVec3::new(0.5, 2.5, 1.8), (128, 115)), Some((64, 57)));
        assert_eq!(placement(&WALL, DVec3::new(1.5, 2.5, 1.8), (128, 115)), None);
    }

    #[test]
    fn overlapping_windows_share_one_opening() {
        let areas = vec![Area::new(60, 10, 20, 30), Area::new(0, 5, 10, 10), Area::new(70, 0, 30, 20)];
        assert_eq!(side_by_side(areas), [Area::new(0, 5, 10, 10), Area::new(60, 0, 40, 40)]);
    }

    #[test]
    fn mirrored_textures_start_from_their_far_side() {
        let texture = TexRect { page: 0, x: 0, y: 0, w: 10, h: 4 };
        let quad = textured(texture, true, Area::new(3, 0, 6, 4), (1, 0));
        assert!((quad.repeat[0] + 0.6).abs() < 1e-6 && (quad.offset[0] - 0.3).abs() < 1e-6);
        let sampled = |pixel: f32| ((0.6 - (pixel + 0.5) / 6.0 * 0.6 + quad.offset[0]) * 10.0).floor();
        assert_eq!([sampled(0.0), sampled(5.0)], [8.0, 3.0]);
    }
}
