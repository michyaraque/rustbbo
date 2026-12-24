use glam::DVec3;
use proto::messages::{
    ConfigurationItemStates, FloorObject, FurnitureAliases, MovePoint, ObjectRemove, StuffData, parse_furni_recolor_update,
    parse_furniture_labels_and_regions, parse_furniture_labels_and_regions_update, parse_object_data_update, parse_objects,
    parse_wired_movements,
};
use proto::wire::{Reader, WireResult};
use room::furni::{gift, pushable};
use room::motion::Move;

use super::registry::{Furni, object_location};
use super::{FurniLayer, SHOW_HIGH_SCORE_IN_STATE, pickup, recolor};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};
use crate::wired::effects::EffectTarget;

const ROLLER_STATES: [&str; 2] = ["1", "2"];

impl FurniLayer {
    pub(super) fn add(ctx: &mut Ctx, object: FloorObject) {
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
        ctx.state.furni.place(object.id, Furni::new(object, class, viewer, received_ms));
    }

    pub(super) fn identify(ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let unknown = ctx.state.furni.floor.values().filter(|f| f.class.is_empty());
        let named: Vec<FloorObject> =
            unknown.filter(|f| boot.gamedata.furnidata.floor(f.object.type_id).is_some()).map(|f| f.object.clone()).collect();
        for object in named {
            Self::add(ctx, object);
        }
    }

    pub(super) fn remove(state: &mut crate::host::State, id: i32, capture: bool) {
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

    pub(super) fn remove_picked(&mut self, ctx: &mut Ctx, removed: &ObjectRemove) {
        let opened = self.opening_presents.iter().position(|&id| id == removed.id);
        if let Some(index) = opened {
            self.opening_presents.swap_remove(index);
        } else if !removed.expired {
            pickup::floor_item(ctx, &mut self.images, removed.id, removed.picker_id);
        }
        Self::remove(ctx.state, removed.id, removed.by_invisible_furni_manager);
    }

    pub(super) fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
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
                    (f.object.x, f.object.y, f.object.z) = (mv.target.x, mv.target.y, mv.target.z);
                    f.object.direction = (mv.rotation % 8) * 45;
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

    pub(super) fn receive(ctx: &mut Ctx, id: i32, data: StuffData) {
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
