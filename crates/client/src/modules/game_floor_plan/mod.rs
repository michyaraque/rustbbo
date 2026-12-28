pub mod advanced;
mod colors;
pub mod draft;
mod draw;
mod heightmap;
mod import;
mod input;
mod plan;
mod preview;
mod sprites;
mod tools;
mod view;
mod views;

use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BuildersClubSubscriptionStatus, FloorHeightMap, GetOccupiedTiles, GetRoomEntryTile, PERK_BUILDER_AT_WORK, PerkAllowances,
    RoomEntryTile, RoomOccupiedTiles, RoomVisualizationSettings,
};
use proto::wire::{Reader, WireResult};
use render::Quad;

use self::colors::HeightColors;
use self::draft::{Drawing, Origin, Publisher};
use self::heightmap::{HeightMapEditor, View};
use self::import::ImportExportDialog;
use self::plan::FloorPlan;
use self::preview::Preview;
use self::view::{EditorView, Pane};
use crate::windows::dropdown::DropPopup;
use crate::host::{Client, Ctx, Event, Frame};

const NAME: &str = "game_floor_plan";
const PREVIEW_UPDATE_MS: f64 = 2000.0;
const BC_COUNTDOWN_MS: f64 = 10_000.0;
const BC_COUNTDOWN_SECONDS: i32 = 10;
const GHOST_FIGURE: &str = "hd-180-1.ch-210-66.lg-270-82.sh-290-81";
const GHOST_DEFAULT_DIRECTION: i32 = 2;
const THICKNESS_MIN: i32 = -2;
const THICKNESS_MAX: i32 = 1;

fn thickness_index(setting: i32) -> usize {
    (setting.clamp(THICKNESS_MIN, THICKNESS_MAX) - THICKNESS_MIN) as usize
}

fn thickness_setting(index: usize) -> i32 {
    match index {
        0 => -2,
        1 => -1,
        3 => 1,
        _ => 0,
    }
}

#[derive(Default)]
struct Images {
    heightmap: Vec<Quad>,
    preview: Vec<Quad>,
    colormap: Vec<Quad>,
    ghost: Vec<Quad>,
    heightmap_ready: bool,
    preview_ready: bool,
    colormap_ready: bool,
}

pub struct FloorPlanEditor {
    plan: FloorPlan,
    last_map: String,
    fixed_walls_height: i32,
    wall_thickness: usize,
    floor_thickness: usize,
    bc_seconds_left: i32,
    bc_countdown: Option<f64>,
    heightmap: HeightMapEditor,
    colors: HeightColors,
    view: Option<EditorView>,
    import: Option<ImportExportDialog>,
    popup: Option<DropPopup>,
    preview_ms: f64,
    preview_due: bool,
    preview_revision: Option<u64>,
    heightmap_view: View,
    preview: Preview,
    images: Images,
    composer: Composer,
    ghost_figure: Vec<FigureEntry>,
    ghost_direction: i32,
    colormap_down: bool,
    wall_slider_down: bool,
    publisher: Publisher,
}

impl Default for FloorPlanEditor {
    fn default() -> Self {
        Self {
            plan: FloorPlan::default(),
            last_map: String::new(),
            fixed_walls_height: -1,
            wall_thickness: 0,
            floor_thickness: 0,
            bc_seconds_left: 0,
            bc_countdown: None,
            heightmap: HeightMapEditor::default(),
            colors: HeightColors::default(),
            view: None,
            import: None,
            popup: None,
            preview_ms: 0.0,
            preview_due: false,
            preview_revision: None,
            heightmap_view: View::default(),
            preview: Preview::default(),
            images: Images::default(),
            composer: Composer::default(),
            ghost_figure: avatar::figure::parse_figure(GHOST_FIGURE),
            ghost_direction: GHOST_DEFAULT_DIRECTION,
            colormap_down: false,
            wall_slider_down: false,
            publisher: Publisher::default(),
        }
    }
}

impl ModuleDef<Client> for FloorPlanEditor {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Floor plan editor for the room heightmap, door and thickness settings")
        .autoload(40)
        .packets(&[
            "FloorHeightMap",
            "RoomEntryTile",
            "RoomOccupiedTiles",
            "RoomVisualizationSettings",
            "BuildersClubSubscriptionStatus",
            "PerkAllowances",
        ])
        .layer(122);
}

impl FloorPlanEditor {
    fn visible(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.window.visible)
    }

    fn may_save(&self, ctx: &Ctx) -> bool {
        self.bc_seconds_left > 0 || ctx.state.me.as_ref().is_some_and(|m| m.is_employee())
    }

    fn screen(ctx: &Ctx) -> (i32, i32) {
        ctx.state.screen.size()
    }

    fn create_window(&mut self, ctx: &mut Ctx) -> bool {
        let Some(boot) = ctx.state.boot.clone() else { return false };
        let mut view = EditorView::new(&boot.content.ui.floor_plan.editor.root, Self::screen(ctx));
        view.add_advanced(advanced::texts::of(ctx.state).advanced);
        self.heightmap.mode = tools::DrawMode::AddTile;
        view.set_mode(self.heightmap.mode);
        if !self.may_save(ctx) {
            view.enable_save(false);
        }
        self.view = Some(view);
        self.images = Images::default();
        self.preview_revision = None;
        self.update_preview();
        self.refresh_heightmap();
        true
    }

    fn set_visible(&mut self, ctx: &mut Ctx, visible: bool) {
        if self.view.is_none() && (!visible || !self.create_window(ctx)) {
            return;
        }
        let Some(view) = self.view.as_mut() else { return };
        view.window.visible = visible;
        if !visible {
            self.popup = None;
            view.drag = None;
            view.lift = None;
            return;
        }
        ctx.state.ui.activate(view.window.id());
        ctx.post(&GetRoomEntryTile);
        ctx.post(&GetOccupiedTiles);
        view.set_thickness(self.wall_thickness, self.floor_thickness);
        view.center_scrolls();
        view.update_wall_height(self.fixed_walls_height);
    }

    fn update_preview(&mut self) {
        self.preview_due = false;
        let Some(view) = self.view.as_mut() else { return };
        if self.preview_revision == Some(self.plan.revision()) {
            return;
        }
        self.preview_revision = Some(self.plan.revision());
        preview::build(&self.plan, &mut self.preview);
        self.images.preview_ready = false;
        view.set_bitmap_size(Pane::Preview, (self.preview.width, self.preview.height));
    }

    fn refresh_heightmap(&mut self) {
        if self.view.is_some() {
            self.heightmap.reset_stroke();
            self.redraw_heightmap();
        }
    }

    fn redraw_heightmap(&mut self) {
        let Some(view) = self.view.as_mut() else { return };
        self.heightmap.view(&self.plan, &mut self.heightmap_view);
        self.images.heightmap_ready = false;
        view.set_bitmap_size(Pane::Heightmap, (self.heightmap_view.width, self.heightmap_view.height));
    }

    fn draw_plan(&mut self, drawing: &Drawing) {
        if !self.visible() || !self.plan.draw(drawing) {
            return;
        }
        self.publisher.comes_from(Origin::Plugin);
        self.ghost_direction = self.plan.entry_dir();
        self.refresh_heightmap();
    }

    fn publish(&mut self, ctx: &mut Ctx) {
        if !self.visible() {
            self.publisher.close();
            ctx.state.floor_draft = None;
        } else if !self.heightmap.is_drawing() {
            self.publisher.publish(&self.plan, &mut ctx.state.floor_draft);
        }
        if let Some(view) = &mut self.view {
            view.show_advanced(!ctx.state.additions.is_without_floor_editor);
        }
        let may_save = self.may_save(ctx);
        if let Some(draft) = &mut ctx.state.floor_draft {
            draft.may_save = may_save;
        }
    }

    fn update_wall_height(&mut self) {
        if let Some(view) = self.view.as_mut() {
            view.update_wall_height(self.fixed_walls_height);
        }
    }

    fn handle(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        if matches!(name, "FloorHeightMap" | "RoomEntryTile" | "RoomOccupiedTiles") {
            self.publisher.comes_from(Origin::Room);
        }
        match name {
            "FloorHeightMap" => {
                let m = FloorHeightMap::parse(r)?;
                self.plan.load(&m.map);
                self.last_map = m.map;
                self.fixed_walls_height = m.fixed_walls_height;
                self.update_preview();
                self.refresh_heightmap();
                self.update_wall_height();
            }
            "RoomEntryTile" => {
                let t = RoomEntryTile::parse(r)?;
                if self.view.is_none() {
                    return Ok(());
                }
                self.plan.set_entry(t.x, t.y);
                self.plan.set_entry_dir(t.direction);
                self.refresh_heightmap();
                self.ghost_direction = self.plan.entry_dir();
            }
            "RoomOccupiedTiles" => {
                let tiles = RoomOccupiedTiles::parse(r)?;
                self.plan.occupied(&tiles.tiles);
                self.refresh_heightmap();
            }
            "RoomVisualizationSettings" => {
                let s = RoomVisualizationSettings::parse(r)?;
                self.floor_thickness = thickness_index(s.floor_thickness);
                self.wall_thickness = thickness_index(s.wall_thickness);
                if let Some(view) = self.view.as_mut() {
                    view.set_thickness(self.wall_thickness, self.floor_thickness);
                }
            }
            "BuildersClubSubscriptionStatus" => {
                self.bc_seconds_left = BuildersClubSubscriptionStatus::parse(r)?.seconds_left;
                self.bc_countdown.get_or_insert(0.0);
            }
            "PerkAllowances" => self.plan.large_allowed = PerkAllowances::parse(r)?.is_allowed(PERK_BUILDER_AT_WORK),
            _ => {}
        }
        Ok(())
    }

    fn countdown(&mut self, ctx: &mut Ctx, dt_ms: f64) {
        let Some(elapsed) = self.bc_countdown.as_mut() else { return };
        *elapsed += dt_ms;
        if *elapsed < BC_COUNTDOWN_MS {
            return;
        }
        *elapsed -= BC_COUNTDOWN_MS;
        self.bc_seconds_left -= BC_COUNTDOWN_SECONDS;
        if self.visible() {
            let allowed = self.may_save(ctx);
            if let Some(view) = self.view.as_mut() {
                view.enable_save(allowed);
            }
        }
    }
}

impl Module<Client> for FloorPlanEditor {
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let dt_ms = dt as f64 * 1000.0;
        self.countdown(ctx, dt_ms);
        self.observe_typing(ctx);
        self.publish(ctx);
        if self.view.is_none() {
            return;
        }
        self.preview_ms += dt_ms;
        if self.preview_ms > PREVIEW_UPDATE_MS {
            self.preview_ms = 0.0;
            self.preview_due = true;
        }
        if self.preview_due {
            self.update_preview();
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::OpenFloorPlanEditor => self.set_visible(ctx, true),
            Event::DrawFloor(ref drawing) => self.draw_plan(drawing),
            Event::SaveFloorPlan if self.visible() => self.save(ctx),
            Event::RoomEntered { .. } | Event::RoomLeft => self.set_visible(ctx, false),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Release { x, y } => self.release(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Wheel { steps, x, y } => self.wheel(ctx, steps, x as i32, y as i32),
            Event::Submit { ref focus } if focus.is(NAME, import::DATA) => self.new_line(ctx),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.paint(ctx, frame);
    }
}
