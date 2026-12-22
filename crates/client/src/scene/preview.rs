use assets::gamedata::Gamedata;
use glam::DVec3;
use render::{DrawList, Filter, Quad, TexRect};
use room::furni::{FurniState, Layer, StillExtras, Visualizer, gift};
use room::heightmap::FloorMap;

use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, PENDING_PAGE};
use crate::imaging::furni_image::{FurniLook, is_loaded};
use crate::imaging::still::Outcome;
use crate::host::Boot;
use crate::modules::game_room::openings::{Openings, Sources, Window};
use crate::modules::game_room::{PlaneCache, PlanePainter, RoomView};
use crate::scene::painter::Painter;
use proto::messages::StuffValues;

const MODEL: &str = "xxxxxxxxx\rx0000000x\rx0000000x\rx0000000x\rx0000000x\rx0000000x\rx0000000x\rx0000000x\rxxxxxxxxx";
const FREE_WALLS: i32 = -1;
const FLOOR: &str = "110";
const WALL: &str = "99999";
const LANDSCAPE: &str = "1.1";
const SCALE: u16 = 64;
const OBJECT_ROOM: i32 = -1;
const SPACES_ROOM: i32 = -2;
const WINDOW_ITEM: i32 = 1;
const FLOOR_SPOT: DVec3 = DVec3::new(2.0, 2.0, 0.0);
pub const WALL_SPOT: DVec3 = DVec3::new(0.5, 2.3, 1.8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Floor,
    Wall,
}

#[derive(Debug, Clone, Copy)]
pub struct Subject<'a> {
    pub look: FurniLook<'a>,
    pub values: Option<&'a StuffValues>,
    pub direction: i32,
    pub placement: Placement,
    pub extra: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct BadgedSubject<'a> {
    pub subject: Subject<'a>,
    pub badge: Option<TexRect>,
}

pub struct LandscapeImages<'a> {
    pub assets: &'a mut AssetStore,
    pub compositions: &'a mut Compositions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lens {
    pub origin: (i32, i32),
    pub scale: i32,
}

pub struct PreviewStage<'a> {
    pub view: &'a RoomView,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
}

struct RenderImages<'a> {
    assets: &'a mut AssetStore,
    compositions: Option<&'a mut Compositions>,
}

pub struct RoomPreview {
    view: RoomView,
    painter: Painter,
    planes: PlaneCache,
    openings: Openings,
    layers: Vec<Layer>,
    visualizer: Visualizer,
    list: DrawList,
    walls_hidden: bool,
}

impl Default for RoomPreview {
    fn default() -> Self {
        Self::build(OBJECT_ROOM, FloorMap::parse(MODEL, false, FREE_WALLS))
    }
}

impl RoomPreview {
    pub fn with_floor(floor: FloorMap) -> Self {
        Self::build(SPACES_ROOM, floor)
    }

    fn build(room_id: i32, floor: FloorMap) -> Self {
        let mut view = RoomView::new(room_id, String::new());
        view.floor_type = FLOOR.into();
        view.wall_type = WALL.into();
        view.set_floor(floor);
        Self {
            view,
            painter: Painter::default(),
            planes: PlaneCache::default(),
            openings: Openings::default(),
            layers: Vec::new(),
            visualizer: Visualizer::default(),
            list: DrawList::default(),
            walls_hidden: false,
        }
    }
}

pub fn view_offset(canvas: (i32, i32), bounds: [i32; 4]) -> (i32, i32) {
    let [left, top, right, bottom] = bounds;
    let x = -((left + right) >> 1);
    let mut y = -((top + bottom) >> 1);
    let room = (canvas.1 - (bottom - top)) >> 1;
    y += if room > 10 { (room - 10).min(15) } else { 5 - (room / 2).max(0) };
    (x, y)
}

pub fn avatar_offset(canvas: (i32, i32), bounds: [i32; 4]) -> (i32, i32) {
    let [left, top, right, bottom] = bounds;
    let y = -((top + bottom) >> 1);
    let room = (canvas.1 - (bottom - top)) >> 1;
    let shift = if room > 10 { (room - 10).min(15) } else { (room / 2).min(0) - 5 };
    (-((left + right) >> 1), y + shift)
}

impl RoomPreview {
    pub fn set_walls_hidden(&mut self, hidden: bool) {
        if self.walls_hidden != hidden {
            self.walls_hidden = hidden;
            self.view.set_settings(hidden, 0, 0);
        }
    }

    pub fn set_surfaces(&mut self, floor: Option<&str>, wall: Option<&str>) {
        self.view.floor_type = floor.unwrap_or(FLOOR).into();
        self.view.wall_type = wall.unwrap_or(WALL).into();
    }

    pub fn set_landscape(&mut self, landscape: Option<&str>) {
        let landscape = landscape.unwrap_or(LANDSCAPE);
        if self.view.landscape_type != landscape {
            self.view.landscape_type = landscape.into();
        }
    }

    pub fn open_wall(&mut self, mask: &str, location: DVec3) {
        if !self.view.windows().iter().any(|window| &*window.mask == mask && window.location == location) {
            self.view.set_windows(&[Window { item: WINDOW_ITEM, mask: mask.into(), location }]);
        }
    }

    pub fn allowed_directions(assets: &mut AssetStore, gamedata: &Gamedata, class: &str) -> Vec<i32> {
        assets
            .furni(class, gamedata)
            .and_then(|c| c.loaded.library.furni.as_ref().and_then(|m| m.size(SCALE)).map(|s| s.allowed_degrees()))
            .unwrap_or_default()
    }

    pub fn paint(
        &mut self,
        boot: &Boot,
        assets: &mut AssetStore,
        white: TexRect,
        canvas: (i32, i32),
        subject: Subject,
        out: &mut Vec<Quad>,
    ) -> Outcome {
        self.paint_badged(boot, assets, white, canvas, BadgedSubject { subject, badge: None }, out)
    }

    pub fn paint_badged(
        &mut self,
        boot: &Boot,
        assets: &mut AssetStore,
        white: TexRect,
        canvas: (i32, i32),
        subject: BadgedSubject,
        out: &mut Vec<Quad>,
    ) -> Outcome {
        self.render(boot, RenderImages { assets, compositions: None }, white, canvas, Some(subject), out)
    }

    pub fn paint_room(&mut self, boot: &Boot, assets: &mut AssetStore, white: TexRect, canvas: (i32, i32), out: &mut Vec<Quad>) -> Outcome {
        self.render(boot, RenderImages { assets, compositions: None }, white, canvas, None, out)
    }

    pub fn paint_landscape(
        &mut self,
        boot: &Boot,
        images: LandscapeImages,
        white: TexRect,
        canvas: (i32, i32),
        window: Option<Subject>,
        out: &mut Vec<Quad>,
    ) -> Outcome {
        let subject = window.map(|subject| BadgedSubject { subject, badge: None });
        self.render(boot, RenderImages { assets: images.assets, compositions: Some(images.compositions) }, white, canvas, subject, out)
    }

    pub fn filters(&self) -> &[Filter] {
        self.list.filters()
    }

    pub fn paint_occupied(
        &mut self,
        boot: &Boot,
        assets: &mut AssetStore,
        white: TexRect,
        occupy: impl FnOnce(PreviewStage) -> Lens,
        out: &mut Vec<Quad>,
    ) -> Outcome {
        self.painter.clear();
        let content = &boot.content;
        PlanePainter { view: &self.view, openings: None, content, assets, painter: &mut self.painter, white, center: [0.0, 0.0] }
            .paint(&mut self.planes);
        let lens = occupy(PreviewStage { view: &self.view, assets, painter: &mut self.painter });
        let composing = self.develop(lens, out);
        if composing { Outcome::Composing } else { Outcome::when_loaded(self.planes.is_loaded()) }
    }

    fn develop(&mut self, lens: Lens, out: &mut Vec<Quad>) -> bool {
        let (x, y) = (lens.origin.0 as f32, lens.origin.1 as f32);
        self.list.clear();
        self.painter.finish(&mut self.list, [0.0, 0.0], lens.scale as f32, None);
        let composing = self.list.quads.iter().any(|quad| quad.tex.page == PENDING_PAGE);
        out.extend(self.list.quads.drain(..).map(|quad| quad.translated(x, y)));
        composing
    }

    pub fn keeps_landscape(&mut self, compositions: &mut Compositions) -> bool {
        self.openings.is_baked(compositions)
    }

    fn render(
        &mut self,
        boot: &Boot,
        images: RenderImages,
        white: TexRect,
        canvas: (i32, i32),
        subject: Option<BadgedSubject>,
        out: &mut Vec<Quad>,
    ) -> Outcome {
        let (content, gamedata) = (&boot.content, &boot.gamedata);
        self.painter.clear();
        let RenderImages { assets, compositions } = images;
        let through_window = compositions.is_some();
        if let Some(compositions) = compositions {
            self.openings.update(&mut Sources { view: &self.view, content, assets, compositions, white });
            self.openings.draw(&mut self.painter, [0.0, 0.0]);
        }
        let openings = through_window.then_some(&self.openings);
        PlanePainter { view: &self.view, openings, content, assets, painter: &mut self.painter, white, center: [0.0, 0.0] }.paint(&mut self.planes);
        let furnished = subject.is_none_or(|badged| is_loaded(assets, badged.subject.look.class));
        let opened = !(through_window && self.openings.is_loading());
        let mut bounds = [-1, -1, 1, 1];
        if let Some(BadgedSubject { subject, badge }) = subject {
            let FurniLook { class, state, color } = subject.look;
            let spot = match subject.placement {
                Placement::Floor => self.view.screen(FLOOR_SPOT),
                Placement::Wall => self.view.wall_screen(WALL_SPOT),
            };
            let badge_size = badge.map(|image| (image.w as u32, image.h as u32));
            if let (Some(content), Some((sx, sy, depth))) = (assets.furni(class, gamedata), spot)
                && let Some(sheet) = content.loaded.sheet
            {
                self.layers.clear();
                self.visualizer.layers_with(
                    content.kind,
                    &content.loaded.library,
                    SCALE,
                    &FurniState { wrapping: Some(gift::wrapping(subject.extra)), ..FurniState::new(subject.direction, state, color) },
                    StillExtras { values: subject.values, image: badge_size },
                    &mut self.layers,
                );
                let at = [sx.round() as f32, sy.round() as f32];
                let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
                for l in &self.layers {
                    let (x, y) = (at[0] as i32 + l.x, at[1] as i32 + l.y);
                    b = [b[0].min(x), b[1].min(y), b[2].max(x + l.frame.w as i32), b[3].max(y + l.frame.h as i32)];
                }
                if !self.layers.is_empty() {
                    bounds = b;
                }
                self.painter.layers_with_image(sheet, badge, at, depth, &self.layers, None);
            }
        }
        let (dx, dy) = view_offset(canvas, bounds);
        let origin = ((canvas.0 >> 1) + dx, (canvas.1 >> 1) + dy);
        let composing = self.develop(Lens { origin, scale: 1 }, out);
        if composing { Outcome::Composing } else { Outcome::when_loaded(furnished && opened && self.planes.is_loaded()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_objects_sit_slightly_below_the_canvas_centre() {
        assert_eq!(view_offset((360, 240), [-20, -60, 20, 0]), (0, 45));
        assert_eq!(view_offset((360, 240), [-20, -230, 20, 0]), (0, 118));
    }

    #[test]
    fn avatars_that_fill_the_canvas_are_lifted() {
        assert_eq!(avatar_offset((100, 260), [-45, -130, 45, 0]), (0, 80));
        assert_eq!(avatar_offset((100, 130), [-45, -130, 45, 0]), (0, 60));
    }

    #[test]
    fn hiding_walls_leaves_only_the_floor_and_surfaces_can_change() {
        let mut preview = RoomPreview::default();
        assert!(preview.view.shapes().iter().any(|s| s.kind != room::planes::PlaneKind::Floor));
        preview.set_walls_hidden(true);
        assert!(preview.view.shapes().iter().all(|s| s.kind == room::planes::PlaneKind::Floor));
        preview.set_walls_hidden(false);
        assert!(preview.view.shapes().iter().any(|s| s.kind != room::planes::PlaneKind::Floor));
        preview.set_surfaces(Some("301"), Some("501"));
        assert_eq!((preview.view.floor_type.as_str(), preview.view.wall_type.as_str()), ("301", "501"));
        preview.set_surfaces(None, None);
        assert_eq!((preview.view.floor_type.as_str(), preview.view.wall_type.as_str()), (FLOOR, WALL));
    }
}
