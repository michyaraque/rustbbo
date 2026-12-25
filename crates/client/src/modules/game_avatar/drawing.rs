use avatar::compose::{Composer, Scale};
use avatar::figure::parse_figure;
use glam::DVec3;
use render::{Caster, Quad, Shape, Surface};
use room::motion::MovingObject;
use room::wired_effect::Look as WiredLook;

use super::additions::AdditionPainter;
use super::pet::PetPainter;
use super::placing::{self, is_placing_unit};
use super::render::{AvatarPainter, OWN_AVATAR_LIFT, PLACEHOLDER_FIGURE, Painting, SpriteBounds, painted};
use super::stage::{Spot, Stage};
use super::unit::own_unit;
use super::{Avatars, Unit, Units, experience, habbicon, overhead};
use crate::engine::pick::Target;
use crate::host::{Ctx, Frame, State};
use crate::modules::game_room::RoomView;
use crate::scene::lighting::{self, Footprint, carried_flame, glows_of_effect};
use crate::scene::painter::{Owner, UNDYED};
use crate::wired::effects::EffectTarget;

const SMALL_SCALE_LIMIT: i32 = 48;
const HALF_WIDTH: f32 = 0.25;

struct Bodies<'a> {
    avatars: AvatarPainter<'a>,
    composer: &'a mut Composer,
    pet_key: &'a mut String,
    scale: i32,
    time_ms: f64,
}

impl Bodies<'_> {
    fn shine(&mut self, unit: &Unit, place: DVec3) {
        let AvatarPainter { painting, painter, .. } = &mut self.avatars;
        if !painter.room_lights.is_on() {
            return;
        }
        let target = Target::Unit(unit.info.index);
        let footprint = Footprint::standing(place, [1.0; 3], 0, self.scale as u16);
        for sprite in &unit.look.composed.sprites {
            let Some(loaded) = painting.assets.peek(painting.content.map.name(sprite.library)) else { continue };
            glows_of_effect(sprite, &loaded.library.emissions, footprint, target).for_each(|source| painter.room_lights.add(source));
        }
        if let Some(source) = unit.carry.and_then(|carried| carried_flame(carried.item, place, target)) {
            painter.room_lights.add(source);
        }
    }

    fn paint(&mut self, unit: &mut Unit, spot: Spot, wired: WiredLook) -> Option<SpriteBounds> {
        let Spot { at, depth, .. } = spot;
        let avatars = &mut self.avatars;
        let Some(pet) = &mut unit.pet else {
            avatars.wired = wired;
            return avatars.paint(self.composer, unit, at, depth, self.time_ms);
        };
        PetPainter {
            gamedata: avatars.painting.gamedata,
            assets: avatars.painting.assets,
            painter: avatars.painter,
            compositions: avatars.compositions,
            glow: avatars.glow,
            scale: self.scale,
            key: self.pet_key,
            holder: avatars.holder,
            chooser: avatars.chooser,
        }
        .paint(pet, unit.info.index, at, depth, self.time_ms, wired)
    }
}

fn follow_mouse(quads: &mut [Quad], bounds: SpriteBounds, mouse: (i32, i32)) {
    let shift = [
        (mouse.0 as f32 - ((bounds.left + bounds.right) / 2) as f32).round(),
        (mouse.1 as f32 - ((bounds.top + bounds.bottom) / 2) as f32).round(),
    ];
    for quad in quads {
        quad.origin = [quad.origin[0] + shift[0], quad.origin[1] + shift[1]];
    }
}

impl Avatars {
    pub(super) fn draw_units(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        if !state.room.as_ref().is_some_and(RoomView::is_ready) {
            return;
        }
        self.load_effects(state);
        self.draw_overheads(state, frame, time_ms);
        self.draw_bodies(state, frame, time_ms);
    }

    fn load_effects(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        for unit in state.units.map.values().filter(|unit| unit.effect.id > 0 && unit.pet.is_none()) {
            self.effects.load(&boot.content.avatar, &boot.gamedata, &mut state.assets, unit.effect.id);
        }
        for effect in state.dressing.units.values().filter_map(|dress| dress.effect).filter(|effect| effect.id > 0) {
            self.effects.load(&boot.content.avatar, &boot.gamedata, &mut state.assets, effect.id);
        }
    }

    fn draw_overheads(&mut self, state: &mut State, frame: &mut Frame, time_ms: f64) {
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let stage = Stage { view, cinematic: &state.cinematic, dressing: &state.dressing, center: state.screen.center(), time_ms };
        let mut bubble = habbicon::Bubble {
            library: &mut state.habbicons.library,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
            small: (view.geometry.scale() as i32) < SMALL_SCALE_LIMIT,
        };
        habbicon::paint_all(&mut state.units, &stage, &state.stacked_additions, &mut bubble);
        let mut additions =
            AdditionPainter { assets: &mut state.assets, library: &boot.content.avatar.render_lib, painter: &mut frame.painter };
        overhead::paint(&state.units, &stage, &mut additions);
        let mut bubble = experience::Bubble {
            painter: &mut frame.painter,
            text: &mut state.text,
            assets: &mut state.assets,
            compositions: &mut state.compositions,
            ui: &boot.content.ui,
            white: state.screen.white,
            scratch: &mut self.scratch,
        };
        experience::paint_all(&mut state.units, &stage, &mut bubble);
    }

    fn draw_bodies(&mut self, state: &mut State, frame: &mut Frame, time_ms: f64) {
        let own = own_unit(state);
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let stage = Stage { view, cinematic: &state.cinematic, dressing: &state.dressing, center: state.screen.center(), time_ms };
        if self.placeholder.is_empty() {
            self.placeholder = parse_figure(PLACEHOLDER_FIGURE);
        }
        let scale = view.geometry.scale() as i32;
        let mut bodies = Bodies {
            avatars: AvatarPainter {
                painting: Painting {
                    effects: self.effects.effects(&boot.content.avatar),
                    content: &boot.content.avatar,
                    gamedata: &boot.gamedata,
                    assets: &mut state.assets,
                    placeholder: &self.placeholder,
                },
                painter: &mut frame.painter,
                scale: if scale < SMALL_SCALE_LIMIT { Scale::Small } else { Scale::Large },
                compositions: &mut state.compositions,
                glow: &mut self.glow,
                image: &mut self.image,
                wired: WiredLook::default(),
                holder: false,
                lift: 0.0,
                chooser: state.chooser,
            },
            composer: &mut self.composer,
            pet_key: &mut self.pet_key,
            scale,
            time_ms,
        };
        let Units { map, moving, .. } = &mut state.units;
        for unit in map.values_mut() {
            let Some(spot) = stage.unit(unit) else { continue };
            let index = unit.info.index;
            bodies.avatars.painter.set_light(spot.light);
            bodies.avatars.painter.set_owner(Some(Owner::Object(Target::Unit(index))));
            let target = Target::Unit(index);
            let mut dress = state.dressing.of(target).copied();
            let mut wired = state.dressing.look(target, state.wired_effects.look(EffectTarget::Unit(index)));
            if let Some(moving) = moving {
                wired.alpha_multiplier *= moving.alpha_of(index);
            }
            bodies.avatars.lift = if own == Some(index) { OWN_AVATAR_LIFT } else { 0.0 };
            bodies.avatars.holder = state.holder_highlights.users.contains(&index);
            bodies.avatars.painter.set_dye(dress.map_or(UNDYED, |dress| dress.dye));
            if let Some(dress) = &mut dress {
                dress.exchange(unit);
            }
            let sides = (unit.body, unit.head);
            if let Some(direction) = dress.and_then(|dress| dress.direction) {
                (unit.body, unit.head) = (direction, direction);
            }
            let at = spot.place.to_array().map(|value| value as f32);
            let cast = bodies.avatars.painter.room_lights.cast(target, Caster { at, half_width: HALF_WIDTH, shape: Shape::Body });
            bodies.avatars.painter.stand(lighting::upright(spot.place));
            bodies.avatars.painter.cast(cast);
            bodies.shine(unit, spot.place);
            unit.bounds = bodies.paint(unit, spot, wired);
            bodies.avatars.painter.stand(Surface::UNLIT);
            (unit.body, unit.head) = sides;
            if let Some(dress) = &mut dress {
                dress.exchange(unit);
            }
            if unit.pet.is_none()
                && let Some(capture) = state.capture.recording()
            {
                capture.avatars.push(painted(unit, spot.at, spot.depth, bodies.avatars.lift, &wired));
            }
            if let Some(stack) = state.stacked_additions.variable_fx_bounds(index) {
                let stack = SpriteBounds { left: stack.left, top: stack.top, right: stack.right, bottom: stack.bottom };
                unit.bounds = Some(unit.bounds.map_or(stack, |bounds| bounds.union(stack)));
            }
        }
        bodies.avatars.painter.set_light(0);
        bodies.avatars.painter.set_owner(None);
        bodies.avatars.holder = false;
        bodies.avatars.lift = 0.0;
        bodies.avatars.painter.set_dye(UNDYED);
        let placing = state.placing_unit.as_ref().filter(|_| is_placing_unit(state.placing));
        let Some(unit) = self.preview.sync(placing) else { return };
        if moving.is_some_and(|m| m.is_valid()) {
            return;
        }
        let look = |alpha_multiplier| WiredLook { alpha_multiplier, click_through: true, ..WiredLook::default() };
        if let Some((location, spot)) = state.hover_tile.filter(|_| moving.is_none()).and_then(|tile| stage.tile(tile)) {
            unit.motion = MovingObject::at(location);
            bodies.paint(unit, spot, look(placing::PREVIEW_ALPHA));
            return;
        }
        self.icon.clear();
        bodies.avatars.painter = &mut self.icon;
        let bounds = bodies.paint(unit, Spot { at: [0.0, 0.0], depth: 0.0, light: 0, place: DVec3::ZERO }, look(1.0));
        if let Some(bounds) = bounds {
            let start = frame.overlay.quads.len();
            self.icon.finish(&mut frame.overlay, [0.0, 0.0], 1.0, None);
            follow_mouse(&mut frame.overlay.quads[start..], bounds, state.ui.mouse);
        }
    }
}
