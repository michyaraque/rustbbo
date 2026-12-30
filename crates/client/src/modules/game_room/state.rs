use glam::{DVec2, DVec3};
use super::camera::{self, Scene};
use super::framing::{Extent, Islands, Tile};
use super::openings::Window;
use super::stacking::StackingBits;
use proto::messages::{AreaHide, GuestRoom, HeightMap};
use room::geometry::RoomGeometry;
use room::heightmap::{Door, FloorMap, thickness};
use room::planes::{FloorHole, PlaneData, RoomPlanes, TileArea};
use room::scene::{LegacyWalls, WallItemSize, WallLocation, WallSpot};
use room::scene::{PlaneShape, plane_shapes, tile_at};

use crate::scene::area_selection::{Area, Highlight};
use crate::scene::dressing::Visibility;

const LEGACY_SCALE: f64 = 64.0;
const LEFT_WALL: i32 = 90;
const RIGHT_WALL: i32 = 180;
const WALL_MIDDLE: f64 = 1.8;
const FLOOR_TOLERANCE: f64 = 0.02;
const NEIGHBOURS: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
const LEGACY_SMALL_SCALE: f64 = 32.0;
const HEIGHT_EPSILON: f64 = 0.01;
const SMALL_SCALE: f64 = 32.0;
const HIGHLIGHT_DEPTH: f64 = -100.0;
const SEED_MIN_X: i32 = 423;
const SEED_MAX_X: i32 = 671;
const SEED_MIN_Y: i32 = 913;
const SEED_MAX_Y: i32 = 7509;
const SEED_FACTOR: i32 = 7613;
const SEED_INCREMENT: i32 = 517;

struct DoorMask {
    width: f64,
    height: f64,
    registration_y: f64,
}

const DOOR_MASK_64: DoorMask = DoorMask { width: 32.0, height: 88.0, registration_y: 86.0 };
const DOOR_MASK_32: DoorMask = DoorMask { width: 16.0, height: 45.0, registration_y: 42.0 };

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomRights {
    pub owner: bool,
    pub granted_level: i32,
}

fn extent(s: &PlaneShape) -> Extent {
    let corners =
        [s.origin, [s.origin[0] + s.axis_u[0], s.origin[1] + s.axis_u[1]], [s.origin[0] + s.axis_v[0], s.origin[1] + s.axis_v[1]]];
    corners.into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
        [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
    })
}

fn bounds(shapes: &[PlaneShape]) -> Extent {
    shapes.iter().map(extent).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, e| {
        [b[0].min(e[0]), b[1].min(e[1]), b[2].max(e[2]), b[3].max(e[3])]
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallPlace {
    pub point: DVec3,
    pub direction: i32,
}

pub struct RoomView {
    pub room_id: i32,
    pub details: Option<Box<GuestRoom>>,
    pub rights: RoomRights,
    pub free_furni_movements: bool,
    pub chooser_disabled: bool,
    pub hand_items_blocked: bool,
    pub playing_game: bool,
    pub decorating: bool,
    pub model: String,
    pub geometry: RoomGeometry,
    pub door: Option<Door>,
    pub stack: Vec<i16>,
    pub stack_width: i32,
    pub stacking: StackingBits,
    pub floor_type: String,
    pub wall_type: String,
    pub landscape_type: String,
    windows: Vec<Window>,
    revision: u64,
    planes: Vec<PlaneData>,
    parser: Option<RoomPlanes>,
    legacy: Option<RoomPlanes>,
    shapes: Vec<PlaneShape>,
    map: Option<FloorMap>,
    entry: Option<(i32, i32)>,
    wall_thickness: i32,
    floor_thickness: i32,
    walls_hidden: bool,
    concealed: Concealed,
    bounds: [f32; 4],
    islands: Islands,
    area_changes: u32,
    height_changes: u32,
    furnished: Vec<i16>,
    holes: Vec<FloorHole>,
    furni_holes: Vec<FloorHole>,
    highlight: Option<(Area, Highlight)>,
    highlight_shapes: Vec<PlaneShape>,
    pub camera_init: Option<DVec3>,
    surroundings: Surroundings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Concealed {
    pub walls: Visibility,
    pub ground: Visibility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surroundings {
    Hotel,
    Arena,
}

impl RoomView {
    pub fn new(room_id: i32, model: String) -> Self {
        Self {
            room_id,
            details: None,
            rights: RoomRights::default(),
            free_furni_movements: false,
            chooser_disabled: false,
            hand_items_blocked: false,
            playing_game: false,
            decorating: false,
            model,
            geometry: RoomGeometry::new(RoomGeometry::ZOOMED_IN),
            door: None,
            stack: Vec::new(),
            stack_width: 0,
            stacking: StackingBits::default(),
            floor_type: "111".into(),
            wall_type: "201".into(),
            landscape_type: "1".into(),
            windows: Vec::new(),
            revision: 0,
            planes: Vec::new(),
            parser: None,
            shapes: Vec::new(),
            map: None,
            entry: None,
            wall_thickness: 0,
            floor_thickness: 0,
            walls_hidden: false,
            concealed: Concealed::default(),
            bounds: [0.0; 4],
            islands: Islands::default(),
            area_changes: 0,
            height_changes: 0,
            furnished: Vec::new(),
            legacy: None,
            holes: Vec::new(),
            furni_holes: Vec::new(),
            highlight: None,
            highlight_shapes: Vec::new(),
            camera_init: None,
            surroundings: Surroundings::Hotel,
        }
    }

    pub fn arena(room_id: i32, map: FloorMap) -> Self {
        let mut view = Self::new(room_id, String::new());
        view.geometry = RoomGeometry::new(RoomGeometry::ZOOMED_OUT);
        view.surroundings = Surroundings::Arena;
        view.walls_hidden = true;
        view.set_floor(map);
        view
    }

    pub fn fixed_camera(&self) -> Option<DVec2> {
        let (min_x, min_y, max_x, max_y) = self.whole().filter(|_| self.surroundings == Surroundings::Arena)?.bounds();
        let middle = |low: i32, high: i32| f64::from(low + high) / 2.0 - 1.0;
        Some(self.geometry.screen_point(DVec3::new(middle(min_x, max_x), middle(min_y, max_y), 0.0)))
    }

    pub fn shapes(&self) -> &[PlaneShape] {
        &self.shapes
    }

    pub fn highlight(&self) -> Option<(Highlight, &[PlaneShape])> {
        self.highlight.map(|(_, kind)| (kind, self.highlight_shapes.as_slice()))
    }

    pub fn set_highlight(&mut self, highlight: Option<(Area, Highlight)>) {
        if self.highlight != highlight {
            self.highlight = highlight;
            self.rebuild_highlight();
        }
    }

    fn rebuild_highlight(&mut self) {
        self.highlight_shapes.clear();
        let (Some((area, _)), Some(parser)) = (self.highlight, self.parser.as_mut()) else { return };
        let planes = parser.area_planes(TileArea { x: area.x, y: area.y, width: area.width, length: area.length });
        self.highlight_shapes = plane_shapes(&self.geometry, &planes);
        for shape in &mut self.highlight_shapes {
            shape.sort += HIGHLIGHT_DEPTH;
        }
    }

    pub fn floor_map(&self) -> Option<&FloorMap> {
        self.map.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn windows(&self) -> &[Window] {
        &self.windows
    }

    pub fn set_windows(&mut self, windows: &[Window]) {
        if self.windows != windows {
            self.windows.clear();
            self.windows.extend_from_slice(windows);
            self.revision += 1;
        }
    }

    pub fn planes(&self) -> &[PlaneData] {
        &self.planes
    }

    pub fn plane(&self, index: usize) -> Option<&PlaneData> {
        self.planes.get(index)
    }

    pub fn plane_seed(&self, index: usize) -> i32 {
        let (min_x, min_y, max_x, max_y) = self.parser.as_ref().map_or((0, 0, 0, 0), RoomPlanes::bounds);
        let room = min_x * SEED_MIN_X + max_x * SEED_MAX_X + min_y * SEED_MIN_Y + max_y * SEED_MAX_Y;
        (0..=index).fold(room, |seed, _| seed.wrapping_mul(SEED_FACTOR).wrapping_add(SEED_INCREMENT))
    }

    pub fn size(&self) -> (i32, i32) {
        self.map.as_ref().map_or((0, 0), |map| (map.width as i32, map.height as i32))
    }

    pub fn is_ready(&self) -> bool {
        self.map.is_some()
    }

    pub fn set_floor(&mut self, map: FloorMap) {
        self.map = Some(map);
        self.rebuild();
    }

    pub fn set_area_hides(&mut self, hides: &[AreaHide]) {
        self.holes.clear();
        for &hide in hides {
            self.apply_area_hide(hide);
        }
        self.rebuild();
    }

    pub fn update_area_hide(&mut self, hide: AreaHide) {
        self.apply_area_hide(hide);
        self.area_changes = self.area_changes.wrapping_add(1);
        self.rebuild();
    }

    pub fn hides_an_area(&self, furni_id: i32) -> bool {
        self.holes.iter().any(|hole| hole.id == furni_id)
    }

    fn apply_area_hide(&mut self, hide: AreaHide) {
        self.holes.retain(|h| h.id != hide.furni_id);
        if hide.on {
            let AreaHide { furni_id: id, root_x: x, root_y: y, width, length: height, invert, .. } = hide;
            self.holes.push(FloorHole { id, x, y, width, height, invert });
        }
    }

    pub fn set_furni_holes(&mut self, holes: &[FloorHole]) {
        if self.furni_holes != holes {
            self.furni_holes = holes.to_vec();
            self.rebuild();
        }
    }

    pub fn set_entry(&mut self, x: i32, y: i32) {
        self.entry = Some((x, y));
    }

    pub fn set_settings(&mut self, walls_hidden: bool, wall: i32, floor: i32) {
        (self.walls_hidden, self.wall_thickness, self.floor_thickness) = (walls_hidden, wall, floor);
        self.rebuild();
    }

    pub fn conceal(&mut self, concealed: Concealed) {
        if self.concealed != concealed {
            self.concealed = concealed;
            self.rebuild();
        }
    }

    pub fn set_stack(&mut self, map: HeightMap) {
        self.stack_width = map.width;
        self.stack = map.heights;
        self.furnished.clone_from(&self.stack);
        self.group_tiles();
    }

    fn hides(&self, x: i32, y: i32) -> bool {
        let covers = |hole: &&FloorHole| (hole.x..hole.x + hole.width).contains(&x) && (hole.y..hole.y + hole.height).contains(&y);
        let mut holes = self.holes.iter().chain(&self.furni_holes);
        let is_cut = holes.clone().filter(|hole| !hole.invert).any(|hole| covers(&hole));
        let is_kept = holes.clone().filter(|hole| hole.invert).any(|hole| covers(&hole));
        is_cut || (holes.any(|hole| hole.invert) && !is_kept)
    }

    fn tiles(&self) -> Vec<Tile> {
        let Some(map) = &self.map else { return Vec::new() };
        let at = (0..map.height as i32).flat_map(|y| (0..map.width as i32).map(move |x| (x, y)));
        let tiles = at.filter_map(|(x, y)| {
            let floor = map.get(x, y);
            (floor >= 0).then_some(Tile { at: (x, y), floor })
        });
        let tiles: Vec<Tile> = tiles.collect();
        let is_furnished = |tile: &Tile| {
            let (x, y) = tile.at;
            let raw = (x < self.stack_width).then(|| self.furnished.get((y * self.stack_width + x) as usize)).flatten();
            raw.is_some_and(|&raw| self.stacking.height(raw) > f64::from(tile.floor))
        };
        let is_bare = |tile: &Tile| self.hides(tile.at.0, tile.at.1) && !is_furnished(tile);
        let seen: Vec<Tile> = tiles.iter().copied().filter(|tile| !is_bare(tile)).collect();
        if seen.is_empty() { tiles } else { seen }
    }

    fn group_tiles(&mut self) {
        if self.surroundings == Surroundings::Hotel {
            self.islands = Islands::of(&self.geometry, &self.tiles());
        }
    }

    pub fn update_stack(&mut self, x: i32, y: i32, value: i16) {
        if let Some(cell) =
            (x >= 0 && x < self.stack_width).then(|| (y * self.stack_width + x) as usize).and_then(|i| self.stack.get_mut(i))
        {
            *cell = value;
            self.height_changes = self.height_changes.wrapping_add(1);
        }
    }

    pub fn height_changes(&self) -> u32 {
        self.height_changes
    }

    pub fn can_place(&self, x: i32, y: i32, width: i32, length: i32) -> bool {
        let Some(map) = &self.map else { return false };
        (x..x + width).all(|tx| {
            (y..y + length).all(|ty| {
                let stack =
                    (tx >= 0 && tx < self.stack_width).then(|| (ty * self.stack_width + tx) as usize).and_then(|i| self.stack.get(i));
                match stack {
                    Some(&raw) => self.stacking.is_free(raw),
                    None => map.get(tx, ty) >= 0,
                }
            })
        })
    }

    fn stack_cell(&self, x: i32, y: i32) -> Option<i16> {
        let rows = if self.stack_width > 0 { self.stack.len() as i32 / self.stack_width } else { 0 };
        (x >= 0 && x < self.stack_width && y >= 0 && y < rows).then(|| self.stack[(y * self.stack_width + x) as usize])
    }

    pub fn tile_height(&self, x: i32, y: i32) -> f64 {
        self.stack_cell(x, y).map_or(0.0, |raw| self.stacking.height(raw))
    }

    pub fn validate_location(&self, at: (i32, i32), size: (i32, i32), old: (i32, i32), old_size: (i32, i32), always_stackable: bool) -> bool {
        self.validate_location_at(at, size, old, old_size, always_stackable, None)
    }

    pub fn validate_location_at(
        &self,
        at: (i32, i32),
        size: (i32, i32),
        old: (i32, i32),
        old_size: (i32, i32),
        always_stackable: bool,
        height: Option<f64>,
    ) -> bool {
        let rows = if self.stack_width > 0 { self.stack.len() as i32 / self.stack_width } else { 0 };
        let inside = |x: i32, y: i32| x >= 0 && x < self.stack_width && y >= 0 && y < rows;
        let ((x, y), (w, l)) = (at, size);
        if !inside(x, y) || !inside(x + w - 1, y + l - 1) {
            return false;
        }
        let ox = if old.0 < 0 || old.0 >= self.stack_width { 0 } else { old.0 };
        let oy = if old.1 < 0 || old.1 >= rows { 0 } else { old.1 };
        let ow = old_size.0.min(self.stack_width - ox);
        let ol = old_size.1.min(rows - oy);
        let base = height.unwrap_or_else(|| self.tile_height(x, y));
        (y..y + l).all(|ty| {
            (x..x + w).all(|tx| {
                if tx >= ox && tx < ox + ow && ty >= oy && ty < oy + ol {
                    return true;
                }
                let raw = self.stack[(ty * self.stack_width + tx) as usize];
                if always_stackable {
                    return self.stacking.is_room(raw);
                }
                self.stacking.is_free(raw) && (self.stacking.height(raw) - base).abs() <= HEIGHT_EPSILON
            })
        })
    }

    pub fn room_tile_height(&self, x: i32, y: i32) -> Option<f64> {
        self.map.as_ref().map(|m| m.get(x, y)).filter(|&h| h >= 0).map(f64::from)
    }

    pub fn floor_z(&self, x: i32, y: i32) -> f64 {
        let stack = (x >= 0 && x < self.stack_width).then(|| (y * self.stack_width + x) as usize).and_then(|i| self.stack.get(i));
        match stack.and_then(|&v| HeightMap::height(v)) {
            Some(h) => h,
            None => self.map.as_ref().map_or(0.0, |m| m.get(x, y).max(0) as f64),
        }
    }

    fn rebuild(&mut self) {
        let Some(map) = &self.map else { return };
        self.revision += 1;
        self.door = map.door(self.entry).filter(|_| self.surroundings == Surroundings::Hotel);
        if let Some(d) = self.door {
            self.geometry.set_displacement(d.tile(), d.recess());
        }
        let (wall, floor) = (thickness(self.wall_thickness), thickness(self.floor_thickness));
        let walls_hidden = self.walls_hidden;
        let visible = |planes: &mut Vec<PlaneData>| {
            if walls_hidden {
                planes.retain(|p| p.kind == room::planes::PlaneKind::Floor);
            }
        };
        let mut legacy = map.planes_with_holes(wall, floor, &[]);
        let whole = std::mem::take(&mut legacy.planes);
        let holes: Vec<FloorHole> = self.holes.iter().chain(&self.furni_holes).copied().collect();
        if holes.is_empty() {
            self.planes = whole;
            visible(&mut self.planes);
            (self.parser, self.legacy) = (Some(legacy), None);
        } else {
            let mut parser = map.planes_with_holes(wall, floor, &holes);
            self.planes = std::mem::take(&mut parser.planes);
            visible(&mut self.planes);
            (self.parser, self.legacy) = (Some(parser), Some(legacy));
        }
        self.shapes = plane_shapes(&self.geometry, &self.planes);
        self.bounds = bounds(&self.shapes);
        self.group_tiles();
        if self.concealed != Concealed::default() {
            let Concealed { walls, ground } = self.concealed;
            self.planes.retain(|plane| {
                let seen = if plane.kind == room::planes::PlaneKind::Floor { ground } else { walls };
                seen == Visibility::Shown
            });
            self.shapes = plane_shapes(&self.geometry, &self.planes);
        }
        self.rebuild_highlight();
    }

    fn whole(&self) -> Option<&RoomPlanes> {
        self.legacy.as_ref().or(self.parser.as_ref())
    }

    pub fn turn(&mut self, direction: DVec3, depth_direction: DVec3) {
        self.geometry.turn(direction, depth_direction);
        self.shapes = plane_shapes(&self.geometry, &self.planes);
        self.rebuild_highlight();
        self.revision += 1;
    }

    pub fn framing(&self, visible: (f32, f32)) -> [f32; 2] {
        let bounds = self.islands.frame(&self.geometry, visible, None).unwrap_or(self.bounds);
        if bounds[0] > bounds[2] {
            return [0.0, 0.0];
        }
        let on_floor = |t: &DVec3| self.map.as_ref().is_some_and(|m| m.get(t.x as i32, t.y as i32) >= 0);
        let target = self.camera_init.filter(on_floor).map(|at| self.geometry.screen_point(at));
        let middle = DVec2::new(f64::from(bounds[0] + bounds[2]), f64::from(bounds[1] + bounds[3])) / 2.0;
        let visible = (f64::from(visible.0), f64::from(visible.1));
        camera::aim(self.geometry.scale(), bounds, visible, target.unwrap_or(middle)).at.as_vec2().to_array()
    }

    pub fn camera_scene(&self, target: DVec3, screen: (i32, i32)) -> Option<Scene<'_>> {
        let seen = (screen.0 as f32, screen.1 as f32);
        let bounds = self.islands.frame(&self.geometry, seen, Some(target)).unwrap_or(self.bounds);
        (bounds[0] <= bounds[2]).then_some(Scene { geometry: &self.geometry, bounds, area_changes: self.area_changes, screen, target })
    }

    pub fn center_offset(&self) -> [f32; 2] {
        if self.bounds[0] > self.bounds[2] {
            return [0.0, 0.0];
        }
        [-(self.bounds[0] + self.bounds[2]) / 2.0, -(self.bounds[1] + self.bounds[3]) / 2.0]
    }

    pub fn round_location(&self, loc: DVec3) -> DVec3 {
        let (Some(at), Some(above)) = (self.geometry.screen(loc), self.geometry.screen(DVec3::new(loc.x, loc.y, loc.z + 0.01))) else {
            return loc;
        };
        let per_unit = (at.y - above.y) * 100.0;
        let fraction = at.y - (at.y + 0.5).floor();
        DVec3::new(loc.x, loc.y, loc.z + fraction / per_unit)
    }

    pub fn screen(&self, loc: DVec3) -> Option<(f64, f64, f64)> {
        room::scene::object_depth(&self.geometry, loc, false)
    }

    pub fn door_hole(&self, plane: usize) -> Option<[f32; 4]> {
        let d = self.door?;
        let p = self.planes.get(plane)?;
        let scale = self.geometry.scale();
        let mask = if scale <= SMALL_SCALE { DOOR_MASK_32 } else { DOOR_MASK_64 };
        let unit = scale / 2.0;
        let below = mask.height - mask.registration_y;
        room::scene::wall_hole(p, DVec3::new(d.x, d.y, d.z), mask.width / unit, mask.registration_y / unit, below / unit)
    }

    fn wall_tile_height(&self) -> Option<impl Fn(i32, i32) -> f64 + '_> {
        let parser = self.whole()?;
        let door = self.door.map(|d| {
            let tile = if d.direction == 90 { ((d.x - 0.5) as i32, d.y as i32) } else { (d.x as i32, (d.y - 0.5) as i32) };
            (tile, d.z + parser.wall_height())
        });
        Some(move |x: i32, y: i32| match door {
            Some((tile, h)) if tile == (x, y) => h,
            _ => parser.legacy_height(x, y),
        })
    }

    fn legacy_scale(&self) -> f64 {
        if self.map.as_ref().is_some_and(|m| m.small) { LEGACY_SMALL_SCALE } else { LEGACY_SCALE }
    }

    fn legacy_walls(&self) -> Option<LegacyWalls<impl Fn(i32, i32) -> f64 + '_>> {
        let parser = self.whole()?;
        Some(LegacyWalls {
            scale: self.legacy_scale(),
            floor_height: parser.floor_height(),
            width: parser.width(),
            height: parser.height(),
            tile_height: self.wall_tile_height()?,
        })
    }

    pub fn floor_altitude(&self, x: i32, y: i32) -> f64 {
        let Some(height) = self.wall_tile_height() else { return 0.0 };
        let level = height(x, y).trunc();
        let above = level + 1.0;
        let raised = NEIGHBOURS.iter().any(|(dx, dy)| height(x + dx, y + dy).trunc() == above);
        level + if raised { 0.5 } else { 0.0 }
    }

    pub fn fixed_user_location(&self, location: DVec3) -> DVec3 {
        let (x, y) = (location.x as i32, location.y as i32);
        let Some(height) = self.wall_tile_height() else { return location };
        let (stacking, legacy) = (self.tile_height(x, y), height(x, y));
        if (location.z - stacking).abs() < FLOOR_TOLERANCE && (stacking - legacy).abs() < FLOOR_TOLERANCE {
            return DVec3::new(location.x, location.y, self.floor_altitude(x, y));
        }
        location
    }

    pub fn wall_location(&self, location: &WallLocation) -> Option<DVec3> {
        Some(location.location(&self.legacy_walls()?))
    }

    pub fn wall_spot_at(&self, point: DVec3, direction: i32) -> Option<WallSpot> {
        WallSpot::from_point(point, direction, self.legacy_scale(), self.wall_tile_height()?)
    }

    pub fn spot_of(&self, location: &WallLocation) -> Option<WallSpot> {
        match location {
            WallLocation::Spot(spot) => Some(*spot),
            old => self.wall_spot_at(self.wall_location(old)?, old.direction()),
        }
    }

    pub fn wall_spot(&self, local: DVec2) -> Option<WallSpot> {
        let (point, direction) = room::scene::wall_at(&self.geometry, &self.planes, local)?;
        self.wall_spot_at(point, direction)
    }

    pub fn wall_behind(&self, (x, y): (i32, i32), degrees: i32) -> Option<WallPlace> {
        let is_floor = |x: i32, y: i32| self.room_tile_height(x, y).is_some();
        let (left, right) = ((0..=x).rev().take_while(|&x| is_floor(x, y)).last(), (0..=y).rev().take_while(|&y| is_floor(x, y)).last());
        let (left, right) = (left?, right?);
        let is_left = match degrees {
            LEFT_WALL => true,
            RIGHT_WALL => false,
            _ => x - left <= y - right,
        };
        let height = self.map.as_ref()?.get(if is_left { left } else { x }, if is_left { y } else { right }).max(0);
        let height = f64::from(height) + WALL_MIDDLE;
        Some(if is_left {
            WallPlace { point: DVec3::new(f64::from(left) - 0.5, f64::from(y), height), direction: LEFT_WALL }
        } else {
            WallPlace { point: DVec3::new(f64::from(x), f64::from(right) - 0.5, height), direction: RIGHT_WALL }
        })
    }

    pub fn wall_item_spot(&self, local: DVec2, size: WallItemSize) -> Option<WallSpot> {
        let (point, direction) = room::scene::wall_item_at(&self.geometry, &self.planes, local, size)?;
        self.wall_spot_at(point, direction)
    }

    pub fn wall_screen(&self, loc: DVec3) -> Option<(f64, f64, f64)> {
        room::scene::object_depth(&self.geometry, loc, true)
    }

    pub fn pick(&self, local: DVec2) -> Option<(i32, i32)> {
        self.pick_floor(local).map(|(x, y, _)| (x, y))
    }

    pub fn pick_floor(&self, local: DVec2) -> Option<(i32, i32, f64)> {
        tile_at(&self.geometry, &self.planes, local)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use proto::messages::AreaHide;
    use room::heightmap::FloorMap;
    use room::scene::{WallLocation, WallSpot};

    use super::RoomView;

    #[test]
    fn what_hangs_goes_to_the_wall_behind_its_tile() {
        let mut view = RoomView::new(1, "model_test".into());
        view.set_floor(FloorMap::parse("xxxxx\rx0000\rx0000\rx0000\r", false, -1));
        let behind = |at, degrees| view.wall_behind(at, degrees).map(|wall| (wall.point, wall.direction));
        let (left, right) = (Some((DVec3::new(0.5, 2.0, 1.8), 90)), Some((DVec3::new(3.0, 0.5, 1.8), 180)));
        assert_eq!((behind((3, 2), 90), behind((3, 2), 180), behind((3, 2), 0)), (left, right, right));
        assert_eq!(behind((0, 0), 90), None);
    }

    #[test]
    fn floor_holes_never_move_wall_items() {
        let mut view = RoomView::new(1, "model_test".into());
        view.set_floor(FloorMap::parse("xxxx\rx200\rx000\rx000\r", false, -1));
        let item = WallLocation::Spot(WallSpot { wall_x: 2, wall_y: 0, local_x: 8, local_y: 40, right: true });
        let before = view.wall_location(&item).unwrap();
        let hide = AreaHide { furni_id: 9, on: true, root_x: 1, root_y: 1, width: 1, length: 1, invert: false };
        view.set_area_hides(&[hide]);
        assert_eq!(view.wall_location(&item).unwrap(), before);
    }

    #[test]
    fn users_on_the_floor_take_the_floor_altitude_next_to_a_step() {
        let mut view = RoomView::new(1, "model_test".into());
        view.set_floor(FloorMap::parse("xxxx\rx010\rx000\r", false, -1));
        view.set_stack(proto::messages::HeightMap { width: 4, heights: vec![-1, -1, -1, -1, -1, 0, 256, 0, -1, 0, 0, 0] });
        assert_eq!(view.floor_altitude(1, 1), 0.5);
        assert_eq!(view.floor_altitude(1, 2), 0.5);
        assert_eq!(view.fixed_user_location(glam::DVec3::new(1.0, 1.0, 0.0)).z, 0.5);
        assert_eq!(view.fixed_user_location(glam::DVec3::new(1.0, 1.0, 0.4)).z, 0.4);
        assert_eq!(view.fixed_user_location(glam::DVec3::new(2.0, 1.0, 1.0)).z, 1.0);
    }
}
