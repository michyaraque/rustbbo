use assets::furni::{FurniModel, Visualization};
use assets::gamedata::{base_class, color_index};
use render::{Caster, Shape, Surface};
use room::furni::{FurniState, cuboid, gift, pushable};

use super::furni_labels::LabelLogic;
use super::{FurniLayer, SHOW_HIGH_SCORE_IN_STATE, branding, chest_icons, composed, halved, step_on};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Frame, Placement};
use crate::imaging::furni_image::IconLook;
use crate::imaging::mannequin_image;
use crate::scene::dressing::{Place, Visibility};
use crate::scene::lighting::{Footprint, Obstacle, glows_of, is_lamp, is_lit, is_window};
use crate::scene::painter::{PlaneFill, UNDYED};
use crate::scene::placement::PurchaseSpot;
use crate::wired::effects::{EffectTarget, LayerSet, sprite_filter};

const FLOOR_HOLE: &str = "furniture_floor_hole";
const STILL_SHINING_MS: f64 = 1500.0;
const HIGH_SCORE: &str = "furniture_high_score";

impl FurniLayer {
    pub(super) fn draw_furni(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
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
                let kind = boot.gamedata.furnidata.floor(f.object.type_id);
                f.is_window = kind.is_some_and(|kind| is_window(&kind.category, &kind.classname));
                f.is_lamp = kind.is_some_and(is_lamp);
                f.is_walked_on = kind.is_some_and(|kind| kind.canstandon);
                f.pushable = logic_type == Some(pushable::LOGIC_TYPE);
                f.high_score = logic_type == Some(HIGH_SCORE);
                if f.high_score {
                    self.high_scores.push((id, f.object.data.state_number() == SHOW_HIGH_SCORE_IN_STATE));
                }
                f.hole_size = content
                    .loaded
                    .library
                    .furni
                    .as_ref()
                    .filter(|m| &*m.logic_type == FLOOR_HOLE)
                    .map(|m| (m.dimensions[0] as i32, m.dimensions[1] as i32));
                if f.hole_size.is_some() {
                    state.furni.revision += 1;
                }
                state.wired_effects.restore(EffectTarget::Floor(id), now as i32);
                state.furni_labels.restore(id, f.label_logic);
            }
            let wired = state.dressing.look(Target::Furni(id), state.wired_effects.look(EffectTarget::Floor(id)));
            f.visual.set_wired_look(wired);
            let before = f.motion.position();
            f.motion.update(now as i64);
            if f.pushable && f.motion.position() == before {
                f.visual.settle_state(pushable::ANIMATION_NOT_MOVING);
            }
            if state.dressing.hides(Target::Furni(id)) {
                continue;
            }
            frame.painter.set_dye(state.dressing.dye(Target::Furni(id)));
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
            let dress = state.dressing.of(Target::Furni(id));
            f.visual.pretend_state(dress.and_then(|dress| dress.state));
            if let Some(direction) = dress.and_then(|dress| dress.direction).filter(|_| target.is_some()) {
                f.visual.set_direction(direction);
            }
            let Some((sx, sy, depth)) = view.screen(position) else {
                continue;
            };
            let depth = f.arrival.behind_earlier(depth);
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
            let (mut surface, mut cast) = (Surface::UNLIT, 0);
            if frame.painter.room_lights.is_on() && faded != Some(false) {
                let dimensions = content.loaded.library.furni.as_ref().map_or([1.0; 3], |model| model.dimensions);
                let footprint = Footprint::standing(position, dimensions, f.visual.look().direction_degrees, scale);
                let state = f.object.data.state_number();
                let is_lamp = f.is_lamp && content.loaded.library.furni.as_ref().is_some_and(|model| is_lit(model, state));
                for source in glows_of(f.visual.layers(), &content.loaded.library.emissions, is_lamp, footprint, Target::Furni(id)) {
                    frame.painter.room_lights.add(source);
                    f.shone_ms = now;
                }
                let shines = now - f.shone_ms < STILL_SHINING_MS;
                let ground = f.is_walked_on.then(|| footprint.ground(f.visual.layers(), dimensions[2])).flatten();
                surface = ground.map_or_else(|| footprint.surface(f.visual.layers()), |ground| ground.surface);
                let window = f.is_window.then(|| footprint.window(f.visual.layers(), |x, y| view.floor_z(x, y))).flatten();
                let is_floor = |x, y| view.room_tile_height(x, y).is_some();
                let window = window.filter(|(_, opening)| footprint.is_outside(is_floor, opening.facing_x));
                if let Some((middle, opening)) = window {
                    let pane = Caster { at: middle.to_array().map(|value| value as f32), half_width: 0.0, shape: Shape::Pane };
                    if Footprint::has_glass(f.visual.layers(), &content.loaded.library.emissions) {
                        cast = frame.painter.room_lights.cast(Target::Furni(id), pane);
                    }
                    frame.painter.room_lights.open_window(middle, opening, cast);
                }
                if shines {
                    surface = surface.shining();
                } else if let Some(ground) = ground {
                    ground.block.into_iter().for_each(|block| frame.painter.room_lights.block(block));
                } else if window.is_none()
                    && let Some(obstacle) = footprint.obstacle(f.visual.layers(), dimensions, f.visual.look().direction_degrees)
                {
                    if let Some(caster) = footprint.caster(f.visual.layers()) {
                        cast = frame.painter.room_lights.cast(Target::Furni(id), caster);
                    }
                    frame.painter.room_lights.block(Obstacle { caster: cast, ..obstacle });
                }
            }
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
            let filter = if state.holder_highlights.floor.contains(&id) {
                Some(crate::scene::holder_highlight::after_existing(filter))
            } else {
                filter
            };
            let filter = state.chooser.over_object(Target::Furni(id), filter);
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            frame.painter.set_light(state.cinematic.light(Target::Furni(id), [sx, sy]));
            frame.painter.stand(surface);
            frame.painter.cast(cast);
            if f.is_halved {
                self.halved.draw(&mut frame.painter, &mut state.compositions, id, sheet, at, depth, f.visual.layers());
                frame.painter.stand(Surface::UNLIT);
                continue;
            }
            match faded {
                Some(false) => continue,
                Some(true) => {
                    self.layers.clear();
                    self.layers.extend_from_slice(f.visual.layers());
                    crate::scene::placement::fade(&mut self.layers);
                    frame.painter.draw_layers(sheet, image, at, depth, &self.layers, None, filter.as_ref());
                    frame.painter.stand(Surface::UNLIT);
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
            if doll.is_some()
                && let Some(layer) = f.visual.layers().iter().find(|layer| layer.external && !layer.ignore_mouse)
            {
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
            frame.painter.stand(Surface::UNLIT);
            let set = LayerSet { layers: f.visual.body_layers(), sheet, image, at, depth };
            self.glow.draw(&mut frame.painter, &mut state.compositions, EffectTarget::Floor(id), f.visual.wired_look(), set);
        }
        self.sync_guild_badges(&state.furni);
        frame.painter.set_light(0);
        frame.painter.set_dye(UNDYED);
        for (index, ghost) in (0..).zip(&mut state.dressing.ghosts) {
            let Some(content) = state.assets.furni(&ghost.look.class, &boot.gamedata) else { continue };
            if ghost.dress.visibility == Visibility::Hidden {
                continue;
            }
            let spot = match ghost.place {
                Place::Floor(location) => view.screen(location),
                Place::Wall(location) => view.wall_screen(location),
            };
            let (Some(sheet), Some((sx, sy, depth))) = (content.loaded.sheet, spot) else { continue };
            ghost.visual.update(content.kind, &content.loaded.library, i32::from(scale), now);
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            frame.painter.set_dye(ghost.dress.dye);
            frame.painter.layers(sheet, at, depth, ghost.visual.layers(), None);
            let set = LayerSet { layers: ghost.visual.body_layers(), sheet, image: None, at, depth };
            self.glow.draw(&mut frame.painter, &mut state.compositions, EffectTarget::Ghost(index), ghost.visual.wired_look(), set);
        }
        frame.painter.set_dye(UNDYED);
        self.chest_icons.retain(|id| state.furni.floor.contains_key(&id));
        self.screens.retain(&mut state.assets, state.furni.revision, |id| state.furni.floor.contains_key(&id));
        self.composed.retain(state.furni.revision, |id| state.furni.floor.contains_key(&id));
        self.mannequins.retain(|id| state.furni.floor.contains_key(&id));
        self.mover.clear();
        if let Some(m) = state.furni.moving.as_ref().filter(|m| !m.valid)
            && let Some(f) = state.furni.floor.get(&m.id)
        {
            let mouse = [state.ui.mouse.0 as f32, state.ui.mouse.1 as f32];
            let look = IconLook { class: &f.class, color: color_index(&f.class), guild: None, wrapping: f.visual.gift_wrapping() };
            self.images.icon_of(&mut state.assets, &boot.gamedata, look, mouse, &mut self.mover);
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
