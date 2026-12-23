mod animation;
pub mod assets;
mod bitmap;
pub mod boss_bar;
pub(super) mod color;
mod composer;
pub(super) mod draw;
pub(super) mod holder;
pub(super) mod ids;
mod layout;
mod logic;
pub(super) mod model;
pub(super) mod renderers;
mod stack;
mod strips;
pub(super) mod styles;
mod visual;

use std::rc::Rc;
use std::sync::mpsc::Receiver;

use ahash::{AHashMap, AHashSet};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ObjectRemove, VariableFxStatus, parse_variable_fx_configs, parse_variable_fx_configs_removed, parse_variable_fx_status,
    parse_variable_fx_status_removed,
};
use proto::wire::{Reader, WireResult};

use self::assets::{FxAssets, Loaded};
use self::draw::{avatar_anchor, furni_anchor, paint};
use self::holder::{Configs, Entity, Holder};
use self::ids::Category;
use self::logic::{LogicConfig, StatusUpdate};
use self::model::ConfigData;
use self::strips::StripCache;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::wired::values::{Source, ValueOwner};

const NAME: &str = "game_wired_variable_fx";

#[derive(Default)]
pub struct VariableFx {
    loading: Option<Receiver<Result<Loaded, String>>>,
    furni: Configs,
    avatar: Configs,
    holders: AHashMap<Entity, Holder>,
    pending: AHashMap<Entity, Vec<(String, StatusUpdate)>>,
    captured: AHashSet<i32>,
    hovered: Option<Entity>,
    next_addition: u64,
    strips: StripCache,
    gone: Vec<Entity>,
}

impl ModuleDef<Client> for VariableFx {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Wired variable effects drawn above furni and avatars")
        .deps(&["game_furni", "game_avatar"])
        .autoload(47)
        .packets(&[
            "VariableFxConfigs",
            "VariableFxConfigsRemoved",
            "VariableFxStatus",
            "VariableFxStatusRemoved",
            "ObjectRemove",
            "ObjectRemoveMultiple",
        ]);
}

fn ready(state: &State, entity: Entity) -> bool {
    match entity {
        Entity::Furni(id) => state.furni.floor.get(&id).is_some_and(|f| f.ready),
        Entity::Unit(index) => state.units.map.contains_key(&index),
    }
}

fn owner(entity: Entity) -> ValueOwner {
    match entity {
        Entity::Furni(id) => ValueOwner::Furni(id),
        Entity::Unit(index) => ValueOwner::Unit(index),
    }
}

fn status_update(s: &VariableFxStatus, initialize: bool) -> StatusUpdate {
    StatusUpdate {
        config_id: s.config_id(),
        variable_id: s.variable_id().to_string(),
        value: s.value as f64,
        override_range: s.override_range.map(|(lo, hi)| (lo as f64, hi as f64)),
        extra: s.extra.clone(),
        is_initialize: initialize,
    }
}

impl VariableFx {
    fn apply(&mut self, entity: Entity, update: StatusUpdate, now: f64) {
        let configs = if entity.is_user() { &self.avatar } else { &self.furni };
        let hovered = self.hovered == Some(entity);
        let holder = self.holders.entry(entity).or_insert_with(|| {
            let mut h = Holder::default();
            h.logic.set_hovered(hovered);
            h
        });
        holder.logic.upsert(update, now, &configs.logic);
        holder.logic.update_publication(now, &configs.logic);
    }

    fn buffer(&mut self, entity: Entity, key: String, update: StatusUpdate) {
        let list = self.pending.entry(entity).or_default();
        match list.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = update,
            None => list.push((key, update)),
        }
    }

    fn unbuffer(&mut self, entity: Entity, key: &str) {
        if let Some(list) = self.pending.get_mut(&entity) {
            list.retain(|(k, _)| k != key);
            if list.is_empty() {
                self.pending.remove(&entity);
            }
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        let now = ctx.time() * 1000.0;
        match name {
            "VariableFxConfigs" => {
                let configs = parse_variable_fx_configs(r)?;
                for c in &configs {
                    let kind = if c.is_user_fx { &mut self.avatar } else { &mut self.furni };
                    kind.logic.upsert(c.config_id, LogicConfig::from_message(c));
                }
                for c in &configs {
                    if Category::from_id(c.category_id).and_then(|k| k.style(c.style_id)).is_none() {
                        log::warn!("variable fx config {} has no style {} in category {}", c.config_id, c.style_id, c.category_id);
                        break;
                    }
                    let kind = if c.is_user_fx { &mut self.avatar } else { &mut self.furni };
                    kind.visual.upsert(c.config_id, ConfigData::from_message(c));
                }
            }
            "VariableFxConfigsRemoved" => {
                for id in parse_variable_fx_configs_removed(r)? {
                    for kind in [&mut self.avatar, &mut self.furni] {
                        kind.logic.remove(id);
                        kind.visual.remove(id);
                    }
                }
            }
            "VariableFxStatus" => {
                for s in parse_variable_fx_status(r)? {
                    let entity = Entity::of(s.is_user_entity, s.entity_id);
                    ctx.state.wired_values.set(owner(entity), Source::Effect(s.config_id()), s.variable_id(), s.value);
                    if !ready(ctx.state, entity) {
                        self.buffer(entity, s.status_key.clone(), status_update(&s, s.is_initialize));
                        continue;
                    }
                    self.unbuffer(entity, &s.status_key);
                    self.apply(entity, status_update(&s, s.is_initialize), now);
                }
            }
            "VariableFxStatusRemoved" => {
                for removal in parse_variable_fx_status_removed(r)? {
                    let entity = Entity::of(removal.is_user_entity, removal.entity_id);
                    ctx.state.wired_values.remove(owner(entity), Source::Effect(removal.config_id), &removal.variable_id);
                    self.unbuffer(entity, &format!("{}|{}", removal.config_id, removal.variable_id));
                    if !ready(ctx.state, entity) {
                        continue;
                    }
                    let configs = if entity.is_user() { &self.avatar } else { &self.furni };
                    if let Some(holder) = self.holders.get_mut(&entity) {
                        holder.logic.remove(removal.config_id, &removal.variable_id);
                        holder.logic.update_publication(now, &configs.logic);
                    }
                }
            }
            "ObjectRemove" => {
                let m = ObjectRemove::parse(r)?;
                self.mark_removal(m.id, m.by_invisible_furni_manager);
            }
            "ObjectRemoveMultiple" => {
                let ids: Vec<i32> = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
                let _picker = r.int()?;
                let capture = r.bool()?;
                for id in ids {
                    self.mark_removal(id, capture);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn mark_removal(&mut self, id: i32, capture: bool) {
        if capture {
            self.captured.insert(id);
        } else {
            self.captured.remove(&id);
        }
    }

    fn reset(&mut self, ctx: &mut Ctx) {
        self.holders.clear();
        self.strips.clear(&mut ctx.state.assets);
        self.furni = Configs::default();
        self.avatar = Configs::default();
        ctx.state.wired_values.clear();
        ctx.state.stacked_additions.clear_variable_fx();
        ctx.state.stacked_additions.clear_variable_fx_bounds();
        self.pending.clear();
        self.captured.clear();
        self.hovered = None;
    }

    fn poll_assets(&mut self, state: &mut State) {
        let Some(rx) = self.loading.as_ref() else { return };
        match rx.try_recv() {
            Ok(Ok(loaded)) => {
                state.variable_fx_assets = Some(Rc::new(FxAssets::from_loaded(loaded)));
                self.loading = None;
            }
            Ok(Err(e)) => {
                log::warn!("variable fx assets: {e}");
                self.loading = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.loading = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    fn restore_pending(&mut self, state: &State, now: f64) {
        let arrived: Vec<Entity> = self.pending.keys().copied().filter(|&e| ready(state, e)).collect();
        for entity in arrived {
            for (_, update) in self.pending.remove(&entity).unwrap_or_default() {
                self.apply(entity, StatusUpdate { is_initialize: true, ..update }, now);
            }
        }
    }

    fn drop_departed(&mut self, ctx: &mut Ctx) {
        self.gone.clear();
        self.gone.extend(self.holders.keys().copied().filter(|&e| !ready(ctx.state, e)));
        if self.gone.is_empty() {
            return;
        }
        for i in 0..self.gone.len() {
            let entity = self.gone[i];
            let Some(mut holder) = self.holders.remove(&entity) else { continue };
            for (_, texture) in holder.textures.drain() {
                self.strips.release(texture);
            }
            let keep = match entity {
                Entity::Furni(id) => self.captured.remove(&id),
                Entity::Unit(_) => false,
            };
            if keep {
                let list = self.pending.entry(entity).or_default();
                for update in holder.logic.captured() {
                    let key = format!("{}|{}", update.config_id, update.variable_id);
                    list.retain(|(k, _)| *k != key);
                    list.push((key, update));
                }
            } else {
                self.pending.remove(&entity);
                ctx.state.wired_values.forget(owner(entity));
            }
        }
    }

    fn set_hovered(&mut self, entity: Option<Entity>) {
        if entity == self.hovered {
            return;
        }
        if let Some(old) = self.hovered.and_then(|e| self.holders.get_mut(&e)) {
            old.logic.set_hovered(false);
        }
        self.hovered = entity;
        if let Some(new) = entity.and_then(|e| self.holders.get_mut(&e)) {
            new.logic.set_hovered(true);
        }
    }
}

impl Module<Client> for VariableFx {
    fn load(&mut self, ctx: &mut Ctx) {
        self.loading = Some(assets::spawn(ctx.state.assets.http.clone(), ctx.state.settings.client_assets.clone()));
    }

    fn unload(&mut self, ctx: &mut Ctx) {
        self.reset(ctx);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } | Event::RoomLeft => self.reset(ctx),
            Event::Hover { x, y } => {
                let target = if ctx.state.over_ui(x, y) { None } else { crate::modules::game_room::picked_at(ctx.state, x, y) };
                let entity = match target {
                    Some(Target::Furni(id)) => Some(Entity::Furni(id)),
                    Some(Target::Unit(index)) => Some(Entity::Unit(index)),
                    _ => None,
                };
                self.set_hovered(entity);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        self.poll_assets(ctx.state);
        if !self.pending.is_empty() {
            self.restore_pending(ctx.state, now);
        }
        self.drop_departed(ctx);
        if self.hovered.is_some_and(|e| !ready(ctx.state, e)) {
            self.hovered = None;
        }
        let assets = ctx.state.variable_fx_assets.clone();
        for (&entity, holder) in self.holders.iter_mut() {
            let configs = if entity.is_user() { &self.avatar } else { &self.furni };
            holder.tick(configs, assets.as_ref(), &mut self.next_addition, now);
        }
        self.holders.retain(|_, h| !h.is_finished() || !h.textures.is_empty());
        let stacks = &mut ctx.state.stacked_additions;
        stacks.clear_variable_fx();
        for (&entity, holder) in &self.holders {
            if let Entity::Unit(index) = entity {
                stacks.set_variable_fx_top(index, holder.stack.next_target());
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        ctx.state.stacked_additions.clear_variable_fx_bounds();
        if self.holders.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let Some(view) = state.room.as_ref().filter(|v| v.is_ready()) else { return };
        let center = state.screen.center();
        let scale = view.geometry.scale() as i32;
        for (&entity, holder) in self.holders.iter_mut() {
            if !holder.stack.is_shown() {
                for (_, texture) in holder.textures.drain() {
                    self.strips.release(texture);
                }
                continue;
            }
            let placed = match entity {
                Entity::Furni(id) => state.furni.floor.get(&id).and_then(|f| {
                    let anchor = furni_anchor(f.visual.body_layers());
                    view.screen(f.motion.position()).map(|s| (s, anchor))
                }),
                Entity::Unit(index) => state.units.map.get(&index).and_then(|u| {
                    let anchor = Some(avatar_anchor(scale, u.posture.as_deref()));
                    view.screen(u.motion.position()).map(|s| (s, anchor))
                }),
            };
            let Some(((sx, sy, depth), anchor)) = placed else { continue };
            let Some(anchor) = anchor else {
                holder.stack.hide_composite();
                continue;
            };
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            let target = match entity {
                Entity::Furni(id) => Target::Furni(id),
                Entity::Unit(index) => Target::Unit(index),
            };
            frame.painter.set_light(state.cinematic.light(target, [sx, sy]));
            let bounds = paint(holder, at, anchor, depth, &mut self.strips, &mut state.assets, &mut frame.painter);
            if let (Entity::Unit(index), Some(bounds)) = (entity, bounds) {
                state.stacked_additions.set_variable_fx_bounds(index, bounds);
            }
        }
        frame.painter.set_light(0);
    }
}
