use assets::gamedata::base_class;

use super::registry::{FurniRegistry, floor_hole, object_location};
use super::{FurniLayer, moving};
use crate::host::{Placement, State};

impl FurniLayer {
    pub(super) fn sync_move(state: &mut State) {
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

    pub(super) fn rotate_preview(state: &mut State, forward: bool) {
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

    pub(super) fn sync_guild_badges(&mut self, furni: &FurniRegistry) {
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

    pub(super) fn sync_holes(&mut self, state: &mut crate::host::State) {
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
}
