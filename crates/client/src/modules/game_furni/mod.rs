pub mod furni_labels;
pub mod actions;
pub mod background_color;
mod billboard;
pub mod branding;
mod chest_icons;
mod clicks;
mod composed;
pub mod context_menu;
pub mod clothing_change;
pub mod crafting;
pub mod credit;
mod dialog;
pub mod dimmer;
pub mod ecotron_box;
pub mod effect_box;
pub mod external_image;
mod field;
pub mod friend_furni;
mod halved;
mod hex_color;
pub mod high_score;
pub mod label;
pub mod links;
pub mod mannequin;
pub mod moving;
pub mod mystery_box;
pub mod mystery_trophy;
pub mod pet_package;
mod pickup;
mod picture;
pub mod placeholder;
pub mod present;
pub mod recolor;
pub mod rentable_space;
pub mod rent_confirmation;
pub mod requirements;
mod slider;
pub mod stack_height;
mod step_on;
pub mod stickies;
pub mod teleport_relink;
#[cfg(test)]
mod tests;
pub mod trophy;
pub mod video;
pub mod wall_items;
pub mod widget;

use ahash::AHashMap;
use assets::furni::{FurniModel, Visualization};
use assets::gamedata::{base_class, color_index};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{
    ConfigurationItemStates, FloorObject, FurnitureAliases, MovePoint, ObjectRemove, StuffData, parse_furni_recolor_update,
    parse_furniture_labels_and_regions, parse_furniture_labels_and_regions_update, parse_object_data_update, parse_objects,
    parse_wired_movements,
};
use proto::wire::{Reader, WireResult};
use room::furni::bounce::Bounce;
use room::furni::{FurniState, FurniVisualization, Layer, Visualizer, cuboid, gift, pushable};
use room::motion::{Move, MovingObject};

use crate::engine::pick::Target;
use crate::imaging::furni_image::FurniImages;
use crate::scene::placement::PurchaseSpot;
use crate::imaging::mannequin_image::{self, MannequinImages};
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, Placement, State};
use crate::modules::game_furni::furni_labels::LabelLogic;
use crate::scene::painter::PlaneFill;
use crate::wired::effects::{EffectTarget, GlowScratch, LayerSet, sprite_filter};
use room::planes::FloorHole;

const FLOOR_HOLE: &str = "furniture_floor_hole";
const HIGH_SCORE: &str = "furniture_high_score";
const SHOW_HIGH_SCORE_IN_STATE: i32 = 1;
const ROLLER_STATES: [&str; 2] = ["1", "2"];
const HOLE_STATE: i32 = 0;
const DIALOGS: &[&str] = &[
    "game_furni_present",
    "game_furni_ecotron_box",
    "game_furni_pet_package",
    "game_furni_credit",
    "game_furni_mystery_box",
    "game_furni_dimmer",
    "game_furni_background_color",
    "game_furni_stack_height",
    "game_furni_mannequin",
    "game_furni_trophy",
    "game_furni_mystery_trophy",
    "game_furni_recolor",
    "game_furni_requirements",
    "game_furni_friend_furni",
    "game_furni_effect_box",
    "game_furni_rentable_space",
    "game_furni_links",
    "game_furni_teleport_relink",
    "game_furni_video",
    "game_furni_placeholder",
    "game_furni_crafting",
    "game_furni_clothing_change",
    "game_furni_rent_confirmation",
];

pub struct Furni {
    pub object: FloorObject,
    pub class: Box<str>,
    pub visual: FurniVisualization,
    pub ready: bool,
    pub motion: MovingObject,
    pub label_logic: LabelLogic,
    pub received_ms: f64,
    pub pushable: bool,
    pub high_score: bool,
    pub video: bool,
    pub hole_size: Option<(i32, i32)>,
    pub is_halved: bool,
    pub step_on: Option<(f64, f64)>,
    pub forum: bool,
    pub cuboid: Option<(f64, f64)>,
    pub bounce: Bounce,
}

impl Furni {
    pub fn new(object: FloorObject, class: Box<str>, viewer: i32, received_ms: f64) -> Self {
        let look = FurniState::new(object.direction, 0, color_index(&class));
        let mut visual = FurniVisualization::new(look, object.id as u64);
        visual.set_wrapping(Some(gift::wrapping(object.extra)));
        visual.set_viewer(viewer);
        visual.receive(object.data.state_number(), object.data.values.clone());
        Self {
            motion: MovingObject::at(object_location(&object)),
            object,
            class,
            visual,
            ready: false,
            label_logic: LabelLogic::Other,
            received_ms,
            pushable: false,
            high_score: false,
            video: false,
            hole_size: None,
            is_halved: false,
            step_on: None,
            forum: false,
            cuboid: None,
            bounce: Bounce::default(),
        }
    }

    pub fn set_state(&mut self, state: i32) {
        self.object.data.state = state.to_string();
        self.visual.receive(state, self.object.data.values.clone());
    }
}

fn floor_hole(id: i32, object: &FloorObject, size: Option<(i32, i32)>) -> Option<FloorHole> {
    let (width, height) = size.filter(|_| object.data.state_number() == HOLE_STATE)?;
    Some(FloorHole { id, x: object.x, y: object.y, width, height, invert: false })
}

fn object_location(o: &FloorObject) -> DVec3 {
    DVec3::new(o.x as f64, o.y as f64, o.z)
}

pub struct WallFurni {
    pub ready: bool,
    pub class: Box<str>,
    pub type_id: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
    pub data: String,
    pub item_data: String,
    pub anchor: Option<WallAnchor>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAnchor {
    pub x: f64,
    pub y: f64,
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

#[derive(Default)]
pub struct FurniRegistry {
    pub floor: AHashMap<i32, Furni>,
    pub wall: AHashMap<i32, WallFurni>,
    pub invisible_hidden: bool,
    pub revision: u64,
    pub moving: Option<moving::FurniMove>,
    pub placing: Option<moving::FurniMove>,
    pub photo_icon: Option<PhotoIcon>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhotoIcon {
    pub item: i32,
    pub tex: render::TexRect,
}

#[derive(Default)]
pub struct FurniLayer {
    visualizer: Visualizer,
    layers: Vec<Layer>,
    removals: Vec<(f64, ObjectRemove)>,
    opening_presents: Vec<i32>,
    glow: GlowScratch,
    images: FurniImages,
    mover: Vec<render::Quad>,
    holes: Vec<FloorHole>,
    holes_revision: Option<(u64, Option<i32>)>,
    high_scores: Vec<(i32, bool)>,
    chest_icons: chest_icons::ChestIcons,
    mannequins: MannequinImages,
    screens: video::screens::Screens,
    halved: halved::Halved,
    composed: composed::ComposedImages,
    step_on: step_on::StepOn,
    guild_badges: Vec<Box<str>>,
    guilds_found: Option<(u64, usize)>,
}

impl ModuleDef<Client> for FurniLayer {
    const MANIFEST: Manifest = Manifest::new("game_furni")
        .describe("Floor furniture in rooms")
        .deps(&["game_room"])
        .later(DIALOGS)
        .packets(&[
            "FurnitureAliases",
            "ConfigurationItemStates",
            "Objects",
            "ObjectAdd",
            "ObjectUpdate",
            "ObjectRemove",
            "ObjectRemoveMultiple",
            "ObjectDataUpdate",
            "ObjectsDataUpdate",
            "OneWayDoorStatus",
            "DiceValue",
            "ObjectRemoveConfirm",
            "WiredMovements",
            "SlideObjectBundle",
            "FurnitureLabelsAndRegions",
            "FurnitureLabelsAndRegionsUpdate",
            "FurniRecolorUpdate",
        ])
        .layer(10);
}

impl FurniLayer {
    fn add(ctx: &mut Ctx, object: FloorObject) {
        let class: Box<str> = match (&object.static_class, &ctx.state.boot) {
            (Some(c), _) => c.as_str().into(),
            (None, Some(b)) => b.gamedata.furnidata.floor(object.type_id).map_or_else(|| "".into(), |f| f.classname.clone()),
            (None, None) => "".into(),
        };
        ctx.state.furni.revision += 1;
        let received_ms = ctx.time() * 1000.0;
        let viewer = ctx.state.me.as_ref().map_or(0, |me| me.id);
        let floor = &mut ctx.state.furni.floor;
        let (state, values) = (object.data.state_number(), object.data.values.clone());
        if let Some(f) = floor.get_mut(&object.id).filter(|f| f.class == class) {
            let turned = object.direction != f.visual.look().direction_degrees;
            if turned && object_location(&object) == f.motion.position() {
                f.bounce.start(object.direction, received_ms);
            } else {
                f.visual.set_direction(object.direction);
            }
            f.visual.set_wrapping(Some(gift::wrapping(object.extra)));
            f.visual.receive(state, values);
            let location = object_location(&object);
            if f.pushable {
                let now = received_ms as i64;
                match pushable::move_start(f.motion.position(), location) {
                    Some(start) => f.motion.move_to(start, Move::to(Some(location)), now),
                    None => f.motion.move_to(location, Move::to(None), now),
                }
                f.motion.set_interval(pushable::move_interval(state));
            } else {
                f.motion.set_location(location);
            }
            f.object = object;
            f.received_ms = received_ms;
            return;
        }
        floor.insert(object.id, Furni::new(object, class, viewer, received_ms));
    }

    fn identify(ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let unknown = ctx.state.furni.floor.values().filter(|f| f.class.is_empty());
        let named: Vec<FloorObject> =
            unknown.filter(|f| boot.gamedata.furnidata.floor(f.object.type_id).is_some()).map(|f| f.object.clone()).collect();
        for object in named {
            Self::add(ctx, object);
        }
    }

    fn remove(state: &mut crate::host::State, id: i32, capture: bool) {
        if let Some(f) = state.furni.floor.remove(&id) {
            if f.ready {
                state.wired_effects.dispose(EffectTarget::Floor(id), capture);
                state.furni_labels.dispose(id, capture);
            }
        } else if !capture {
            state.wired_effects.dispose(EffectTarget::Floor(id), false);
            state.furni_labels.dispose(id, false);
        }
        state.furni.revision += 1;
    }

    fn remove_picked(&mut self, ctx: &mut Ctx, removed: &ObjectRemove) {
        let opened = self.opening_presents.iter().position(|&id| id == removed.id);
        if let Some(index) = opened {
            self.opening_presents.swap_remove(index);
        } else if !removed.expired {
            pickup::floor_item(ctx, &mut self.images, removed.id, removed.picker_id);
        }
        Self::remove(ctx.state, removed.id, removed.by_invisible_furni_manager);
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "ConfigurationItemStates" => {
                let items = ConfigurationItemStates::parse(r)?;
                ctx.state.furni.invisible_hidden = items.invisible_furni;
            }
            "FurnitureAliases" => {
                for (name, alias) in FurnitureAliases::parse(r)?.aliases {
                    ctx.state.assets.aliases.set(&name, &alias);
                }
            }
            "Objects" => {
                for o in parse_objects(r)? {
                    Self::add(ctx, o);
                }
                log::info!("{} floor items", ctx.state.furni.floor.len());
            }
            "ObjectAdd" => Self::add(ctx, FloorObject::parse_added(r)?),
            "ObjectUpdate" => {
                let mut object = FloorObject::parse(r)?;
                let Some(old) = ctx.state.furni.floor.get(&object.id) else { return Ok(()) };
                object.owner_name = old.object.owner_name.clone();
                Self::add(ctx, object);
            }
            "ObjectRemove" => {
                let m = ObjectRemove::parse(r)?;
                if m.delay_ms > 0 {
                    self.removals.push((ctx.time() * 1000.0 + m.delay_ms as f64, m));
                } else {
                    self.remove_picked(ctx, &m);
                }
            }
            "ObjectRemoveMultiple" => {
                let ids: Vec<i32> = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
                let picker_id = r.int()?;
                let by_invisible_furni_manager = r.bool()?;
                for id in ids {
                    self.remove_picked(ctx, &ObjectRemove { id, expired: false, picker_id, delay_ms: 0, by_invisible_furni_manager });
                }
            }
            "FurnitureLabelsAndRegions" => {
                let entries = parse_furniture_labels_and_regions(r)?;
                let state = &mut *ctx.state;
                let floor = &state.furni.floor;
                let ready = |id: i32| floor.get(&id).filter(|f| f.ready).map(|f| f.label_logic);
                state.furni_labels.replace(&entries, ready, floor.iter().filter(|(_, f)| f.ready).map(|(&id, _)| id));
            }
            "FurnitureLabelsAndRegionsUpdate" => {
                let m = parse_furniture_labels_and_regions_update(r)?;
                let state = &mut *ctx.state;
                let floor = &state.furni.floor;
                state.furni_labels.update(&m.added_or_updated, &m.removed, |id| floor.get(&id).filter(|f| f.ready).map(|f| f.label_logic));
            }
            "WiredMovements" => {
                let m = parse_wired_movements(r)?;
                let now = (ctx.time() * 1000.0) as i64;
                let state = &mut *ctx.state;
                let Some(view) = state.room.as_ref() else { return Ok(()) };
                let point = |p: MovePoint| view.round_location(DVec3::new(p.x as f64, p.y as f64, p.z));
                for mv in &m.furni_moves {
                    let Some(f) = state.furni.floor.get_mut(&mv.furni_id) else { continue };
                    f.visual.set_direction((mv.rotation % 8) * 45);
                    let step = Move {
                        target: Some(point(mv.target)),
                        animation_time: Some(i64::from(mv.animation_time)),
                        overshoot: mv.overshooting_distance.map(i64::from),
                        curve: mv.curve_strength.map(f64::from),
                    };
                    f.motion.move_to(point(mv.source), step, now);
                }
            }
            "SlideObjectBundle" => {
                let m = proto::messages::SlideObjectBundle::parse(r)?;
                for state in ROLLER_STATES {
                    Self::receive(ctx, m.roller_id, proto::messages::StuffData { state: state.into(), ..Default::default() });
                }
                let now = (ctx.time() * 1000.0) as i64;
                let point = |(x, y, z): (i32, i32, f64)| DVec3::new(x as f64, y as f64, z);
                for slide in &m.objects {
                    let Some(f) = ctx.state.furni.floor.get_mut(&slide.id) else { continue };
                    f.motion.move_to(point(slide.source), Move::to(Some(point(slide.target))), now);
                    (f.object.x, f.object.y, f.object.z) = slide.target;
                }
                ctx.state.furni.revision += 1;
            }
            "ObjectDataUpdate" => {
                let (id, data) = parse_object_data_update(r)?;
                Self::receive(ctx, id, data);
            }
            "ObjectsDataUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    let data = proto::messages::StuffData::parse(r)?;
                    Self::receive(ctx, id, data);
                }
            }
            "OneWayDoorStatus" => {
                let status = proto::messages::OneWayDoorStatus::parse(r)?;
                Self::receive(ctx, status.id, status.data());
            }
            "DiceValue" => {
                let dice = proto::messages::DiceValue::parse(r)?;
                Self::receive(ctx, dice.id, dice.data());
            }
            "ObjectRemoveConfirm" => {
                let asked = proto::messages::ObjectRemoveConfirm::parse(r)?;
                ctx.emit(Event::Alert(Alert {
                    kind: AlertKind::ConfirmThen(ConfirmAction::RemoveObject(asked.object)),
                    title: format!("${{{}}}", asked.title),
                    summary: format!("${{{}}}", asked.body),
                }));
            }
            "FurniRecolorUpdate" => {
                for update in parse_furni_recolor_update(r)? {
                    for &id in &update.furni_ids {
                        let Some(f) = ctx.state.furni.floor.get(&id) else { continue };
                        let data = recolor::data::recolored(&f.object.data, &update);
                        Self::receive(ctx, id, data);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn sync_move(state: &mut State) {
        let wanted = match state.placing {
            Some(Placement::Move(id)) => Some(id),
            _ => None,
        };
        if state.furni.moving.as_ref().map(|m| m.id) != wanted {
            if let Some(m) = state.furni.moving.take()
                && let Some(f) = state.furni.floor.get_mut(&m.id)
            {
                f.motion.set_location(m.origin);
                f.visual.set_direction(m.origin_direction);
            }
            if let Some(id) = wanted
                && let Some(f) = state.furni.floor.get(&id)
            {
                let model = state.assets.peek(base_class(&f.class)).and_then(|l| l.library.furni.as_ref());
                match model {
                    Some(model) => {
                        state.furni.moving = Some(moving::FurniMove::start(id, object_location(&f.object), f.object.direction, model))
                    }
                    None => state.placing = None,
                }
            }
        }
        Self::sync_placing(state);
        let (mx, my) = (state.ui.mouse.0 as f32, state.ui.mouse.1 as f32);
        if state.over_ui(mx, my) {
            return;
        }
        let hover = state.hover_tile;
        let Some(view) = state.room.as_ref() else { return };
        if let Some(m) = state.furni.moving.as_mut().filter(|m| m.needs_update(hover)) {
            let target = m.target(view, hover);
            m.apply(hover, target);
            if let Some(f) = state.furni.floor.get_mut(&m.id) {
                f.motion.set_location(target.location);
                f.visual.set_direction(target.direction);
            }
        }
        if let Some(p) = state.furni.placing.as_mut().filter(|p| p.needs_update(hover)) {
            let target = p.target(view, hover);
            p.apply(hover, target);
        }
    }

    fn sync_placing(state: &mut State) {
        let wanted = state.placing.and_then(Placement::insert).filter(|i| !i.wall).map(|i| (i.id, i.type_id));
        let Some((item, type_id)) = wanted else {
            state.furni.placing = None;
            return;
        };
        if state.furni.placing.as_ref().is_some_and(|p| p.id == item) {
            return;
        }
        let Some(boot) = state.boot.as_ref() else { return };
        let Some(kind) = boot.gamedata.furnidata.floor(type_id) else { return };
        let Some(content) = state.assets.furni(&kind.classname, &boot.gamedata) else { return };
        if let Some(model) = content.loaded.library.furni.as_ref() {
            state.furni.placing = Some(moving::FurniMove::place(item, 0, model));
        }
    }

    fn rotate_preview(state: &mut State, forward: bool) {
        let Some(view) = state.room.as_ref() else { return };
        if let Some(m) = state.furni.moving.as_mut()
            && m.rotate(view, forward)
            && let Some(f) = state.furni.floor.get_mut(&m.id)
        {
            f.visual.set_direction(m.direction);
        }
        if let Some(p) = state.furni.placing.as_mut().filter(|p| p.valid) {
            p.rotate(view, forward);
        }
    }

    fn sync_guild_badges(&mut self, furni: &FurniRegistry) {
        let codes = || furni.floor.values().filter_map(|f| f.visual.guild()).map(|guild| &guild.badge).filter(|code| !code.is_empty());
        let found = Some((furni.revision, codes().count()));
        if self.guilds_found == found {
            return;
        }
        self.guilds_found = found;
        self.guild_badges.clear();
        self.guild_badges.extend(codes().cloned());
        self.guild_badges.sort_unstable();
        self.guild_badges.dedup();
    }

    fn sync_holes(&mut self, state: &mut crate::host::State) {
        let key = (state.furni.revision, state.room.as_ref().map(|v| v.room_id));
        if self.holes_revision == Some(key) {
            return;
        }
        self.holes_revision = Some(key);
        self.holes.clear();
        self.holes.extend(state.furni.floor.iter().filter_map(|(&id, f)| floor_hole(id, &f.object, f.hole_size)));
        self.holes.sort_unstable_by_key(|h| h.id);
        if let Some(view) = state.room.as_mut() {
            view.set_furni_holes(&self.holes);
        }
    }

    fn receive(ctx: &mut Ctx, id: i32, data: StuffData) {
        ctx.state.furni.revision += 1;
        if let Some(f) = ctx.state.furni.floor.get_mut(&id) {
            let state = data.state_number();
            if f.pushable {
                f.motion.set_interval(pushable::move_interval(state));
            }
            f.visual.receive(state, data.values.clone());
            f.object.data = data;
            if f.ready && f.high_score {
                ctx.emit(Event::HighScoreDisplay { id, show: state == SHOW_HIGH_SCORE_IN_STATE });
            }
        }
    }
}

impl Module<Client> for FurniLayer {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurnidataUpdated => Self::identify(ctx),
            Event::RoomEntered { .. } => {
                ctx.state.furni_labels.clear();
                ctx.state.furni.floor.clear();
                ctx.state.furni.moving = None;
                ctx.state.furni.placing = None;
                ctx.state.furni.revision += 1;
                self.removals.clear();
                self.opening_presents.clear();
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) && ctx.state.placing.is_none() => clicks::single_click(ctx, x, y),
            Event::Confirmed(ConfirmAction::RemoveObject(object)) => ctx.post(&proto::messages::ConfirmedPickup(object)),
            Event::PresentOpening { furni_id } => self.opening_presents.push(furni_id),
            Event::Wheel { steps, x, y } if steps != 0 && ctx.state.modifiers.none() && !ctx.state.over_ui(x, y) => {
                Self::rotate_preview(ctx.state, steps > 0);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        while let Some(index) = self.removals.iter().position(|(due, _)| *due <= now) {
            let (_, removed) = self.removals.remove(index);
            self.remove_picked(ctx, &removed);
        }
        Self::sync_move(ctx.state);
        self.step_on.follow(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.sync_holes(ctx.state);
        for code in &self.guild_badges {
            crate::imaging::group_badge::ensure(ctx, code);
        }
        let ctx_time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            return;
        };
        if !view.is_ready() {
            return;
        }
        let center = state.screen.center();
        let scale = view.geometry.scale() as u16;
        let moving = state.furni.moving.as_ref().map(|m| (m.id, m.valid));
        let see_through = state.area_selection.look_through();
        let now = ctx_time_ms;
        let hidden = state.furni.invisible_hidden;
        for (&id, f) in state.furni.floor.iter_mut() {
            let key = base_class(&f.class);
            if key.is_empty() {
                continue;
            }
            let image = if f.visual.badge().is_some() {
                self.composed.badge(&mut state.assets, &boot.content.ui, id, &mut f.visual)
            } else if f.visual.guild().is_some() {
                crate::imaging::group_badge::furni_image(&mut state.assets, &state.social, &mut f.visual)
            } else if f.video {
                self.screens.image(&mut state.assets, &boot.gamedata.variables, id, &f.object.data.values, &mut f.visual)
            } else {
                branding::branded_image(&mut state.assets, &mut f.visual)
            };
            let Some(content) = state.assets.furni(&f.class, &boot.gamedata) else {
                continue;
            };
            let Some(sheet) = content.loaded.sheet else { continue };
            if !f.ready {
                f.ready = true;
                f.visual.set_composed(true);
                let logic_type = content.loaded.library.furni.as_ref().map(|m| &*m.logic_type);
                f.label_logic = logic_type.map_or(LabelLogic::Other, LabelLogic::of);
                f.video = content.loaded.library.furni.as_ref().is_some_and(|m| m.visualization == Visualization::Youtube);
                let model = content.loaded.library.furni.as_ref();
                f.forum = model.is_some_and(|m| m.visualization == Visualization::GuildIsometricBadge);
                let tiles = |m: &FurniModel| (f64::from(m.dimensions[0]), f64::from(m.dimensions[1]));
                f.step_on = model.filter(|m| &*m.logic_type == step_on::LOGIC).map(tiles);
                f.cuboid = model.filter(|m| m.visualization == Visualization::Cuboid).map(tiles);
                f.pushable = logic_type == Some(pushable::LOGIC_TYPE);
                f.high_score = logic_type == Some(HIGH_SCORE);
                if f.high_score {
                    self.high_scores.push((id, f.object.data.state_number() == SHOW_HIGH_SCORE_IN_STATE));
                }
                f.hole_size = content.loaded.library.furni.as_ref().filter(|m| &*m.logic_type == FLOOR_HOLE).map(|m| {
                    (m.dimensions[0] as i32, m.dimensions[1] as i32)
                });
                if f.hole_size.is_some() {
                    state.furni.revision += 1;
                }
                state.wired_effects.restore(EffectTarget::Floor(id), now as i32);
                state.furni_labels.restore(id, f.label_logic);
            }
            let wired = state.wired_effects.look(EffectTarget::Floor(id)).unwrap_or_default();
            f.visual.set_wired_look(wired);
            let before = f.motion.position();
            f.motion.update(now as i64);
            if f.pushable && f.motion.position() == before {
                f.visual.settle_state(pushable::ANIMATION_NOT_MOVING);
            }
            let (target, faded) = match moving {
                Some((moved, valid)) if moved == id => (None, Some(valid)),
                _ => (Some(Target::Furni(id)), None),
            };
            let mut position = f.motion.position();
            f.visual.set_altitude(position.z);
            if let Some(hop) = f.bounce.advance(now) {
                position.z += hop.lift;
                f.visual.set_lift(hop.lift);
                if let Some(direction) = hop.turn {
                    f.visual.set_direction(direction);
                }
            }
            let Some((sx, sy, depth)) = view.screen(position) else {
                continue;
            };
            if let Some(size) = f.cuboid {
                if let Some(shape) = cuboid::shape(&view.geometry, position, depth, size, f.visual.look().direction_degrees) {
                    let fill = PlaneFill { tex: state.screen.white, color: cuboid::COLOR, repeat: [1.0, 1.0], offset: [0.0, 0.0] };
                    frame.painter.plane(&shape, center, fill, None);
                }
                continue;
            }
            let furni_chest = content.loaded.library.furni.as_ref().is_some_and(|m| m.visualization == Visualization::FurniChest);
            f.visual.set_invisible_hidden(hidden);
            if f.visual.outfit().is_some() {
                f.visual.set_avatar_image(Some(mannequin_image::SIZE));
            }
            let size = if f.is_halved { halved::SCALE } else { i32::from(scale) };
            let slot = f.visual.thumbnail_slot().filter(|_| f.forum);
            if let (Some(_), Some(slot)) = (image, slot) {
                f.visual.set_thumbnail(Some((slot.width, slot.height)));
            }
            f.visual.update(content.kind, &content.loaded.library, size, now);
            let image = match (image, slot) {
                (Some(badge), Some(slot)) => Some(self.composed.thumbnail(&mut state.compositions, badge, id, slot)),
                _ => image,
            };
            let sources = composed::Sheet { furni: sheet, white: state.screen.white };
            let image = self.composed.painted(&mut state.compositions, &sources, id, &f.visual).or(image);
            let doll = f.visual.outfit().map(|outfit| {
                let mut sources = mannequin_image::Sources {
                    avatar: &boot.content.avatar,
                    gamedata: &boot.gamedata,
                    assets: &mut state.assets,
                    compositions: &mut state.compositions,
                };
                self.mannequins.image(&mut sources, id, outfit, f.visual.direction())
            });
            let image = doll.or(image);
            let filter = sprite_filter(state.furni_filters.floor.get(&id).copied(), &f.visual.wired_look().highlight);
            let filter = if state.holder_highlights.floor.contains(&id) { Some(crate::scene::holder_highlight::after_existing(filter)) } else { filter };
            let filter = state.chooser.over_object(Target::Furni(id), filter);
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            frame.painter.set_light(state.cinematic.light(Target::Furni(id), [sx, sy]));
            if f.is_halved {
                self.halved.draw(&mut frame.painter, &mut state.compositions, id, sheet, at, depth, f.visual.layers());
                continue;
            }
            match faded {
                Some(false) => continue,
                Some(true) => {
                    self.layers.clear();
                    self.layers.extend_from_slice(f.visual.layers());
                    crate::scene::placement::fade(&mut self.layers);
                    frame.painter.draw_layers(sheet, image, at, depth, &self.layers, None, filter.as_ref());
                    continue;
                }
                None if see_through => {
                    self.layers.clear();
                    self.layers.extend_from_slice(f.visual.layers());
                    crate::scene::placement::look_through(&mut self.layers);
                    frame.painter.draw_layers(sheet, image, at, depth, &self.layers, target, filter.as_ref());
                }
                None => frame.painter.draw_layers(sheet, image, at, depth, f.visual.layers(), target, filter.as_ref()),
            }
            if doll.is_some() && let Some(layer) = f.visual.layers().iter().find(|layer| layer.external && !layer.ignore_mouse) {
                for part in self.mannequins.parts(id) {
                    let part = part.translated(at[0] + layer.x as f32, at[1] + layer.y as f32);
                    frame.painter.hit(depth + layer.relative_depth, Target::Furni(id), &part);
                }
            }
            let layers = f.visual.layers().len();
            if furni_chest && let Some(visuals) = chest_icons::visuals(&f.object.data) {
                let direction = f.visual.look().direction_degrees.rem_euclid(360) / 45;
                let spot = chest_icons::Spot { id, at, depth, direction, layers, scale: i32::from(scale), time_ms: now };
                self.chest_icons.draw(&mut frame.painter, &spot, visuals, &boot.gamedata, &mut state.assets, &mut state.compositions);
            }
            let set = LayerSet { layers: f.visual.body_layers(), sheet, image, at, depth };
            self.glow.draw(&mut frame.painter, &mut state.compositions, EffectTarget::Floor(id), f.visual.wired_look(), set);
        }
        self.sync_guild_badges(&state.furni);
        frame.painter.set_light(0);
        self.chest_icons.retain(|id| state.furni.floor.contains_key(&id));
        self.screens.retain(&mut state.assets, state.furni.revision, |id| state.furni.floor.contains_key(&id));
        self.composed.retain(state.furni.revision, |id| state.furni.floor.contains_key(&id));
        self.mannequins.retain(|id| state.furni.floor.contains_key(&id));
        self.mover.clear();
        if let Some(m) = state.furni.moving.as_ref().filter(|m| !m.valid)
            && let Some(f) = state.furni.floor.get(&m.id)
        {
            let mouse = [state.ui.mouse.0 as f32, state.ui.mouse.1 as f32];
            self.images.icon(&mut state.assets, &boot.gamedata, &f.class, color_index(&f.class), mouse, &mut self.mover);
            let start = frame.overlay.quads.len();
            frame.overlay.quads.extend_from_slice(&self.mover);
            state.ui.float(start..frame.overlay.quads.len());
        }
        if let Some(insert) = state.placing.and_then(Placement::insert).filter(|i| !i.wall)
            && let Some(ghost) = state.furni.placing.as_ref().filter(|p| p.valid)
            && let Some(kind) = boot.gamedata.furnidata.floor(insert.type_id)
            && let Some(content) = state.assets.furni(&kind.classname, &boot.gamedata)
            && let (Some(sheet), Some((sx, sy, depth))) = (content.loaded.sheet, view.screen(ghost.location))
        {
            let wrapping = Some(gift::wrapping(insert.extra));
            let look = FurniState { wrapping, ..FurniState::new(ghost.direction, 0, color_index(&kind.classname)) };
            self.layers.clear();
            self.visualizer.layers(content.kind, &content.loaded.library, scale, &look, &mut self.layers);
            crate::scene::placement::fade(&mut self.layers);
            frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, None);
        }
        if let Some(ghost) = state.purchase_ghost.as_ref()
            && let PurchaseSpot::Floor { location, direction } = ghost.spot
            && let Some(content) = state.assets.furni(&ghost.class, &boot.gamedata)
            && let (Some(sheet), Some((sx, sy, depth))) = (content.loaded.sheet, view.screen(location))
        {
            let look = FurniState::new(direction, 0, color_index(&ghost.class));
            self.layers.clear();
            self.visualizer.layers(content.kind, &content.loaded.library, scale, &look, &mut self.layers);
            crate::scene::placement::fade(&mut self.layers);
            frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, None);
        }
        let mut high_scores = std::mem::take(&mut self.high_scores);
        for (id, show) in high_scores.drain(..) {
            ctx.emit(Event::HighScoreDisplay { id, show });
        }
        self.high_scores = high_scores;
    }
}
