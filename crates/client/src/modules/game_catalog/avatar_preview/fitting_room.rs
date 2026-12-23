use avatar::compose::{Composer, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;
use room::wired_effect::Look as WiredLook;

use super::AvatarPreview;
use super::camera::{Framing, Zoom};
use crate::engine::compose::Compositions;
use crate::host::{Boot, State};
use crate::imaging::effect_library::EffectLibrary;
use crate::imaging::still::Outcome;
use crate::modules::game_avatar::render::{AvatarPainter, PLACEHOLDER_FIGURE, Painting};
use crate::modules::game_avatar::{SpriteBounds, Unit};
use crate::scene::chooser_highlight::ChooserHighlight;
use crate::scene::preview::{Lens, PreviewStage, RoomPreview};
use crate::wired::effects::GlowScratch;

const NOTHING_SEEN: [i32; 4] = [-1, -1, 1, 1];

#[derive(Default)]
pub struct FittingRoom {
    composer: Composer,
    effects: EffectLibrary,
    placeholder: Vec<FigureEntry>,
    glow: GlowScratch,
    image: Vec<Quad>,
}

fn extent(at: [f32; 2], body: Option<SpriteBounds>, unit: &Unit) -> [i32; 4] {
    let effects = unit.look.effects.iter().map(|image| SpriteBounds {
        left: image.x,
        top: image.y,
        right: image.x + i32::from(image.tex.w),
        bottom: image.y + i32::from(image.tex.h),
    });
    let (x, y) = (at[0] as i32, at[1] as i32);
    effects.chain(body).reduce(SpriteBounds::union).map_or(NOTHING_SEEN, |b| [x + b.left, y + b.top, x + b.right, y + b.bottom])
}

struct Sitting<'a> {
    unit: &'a mut Unit,
    framing: &'a mut Framing,
    zoom: Zoom,
    canvas: (i32, i32),
    now_ms: f64,
}

impl FittingRoom {
    pub(super) fn paint(
        &mut self,
        room: &mut RoomPreview,
        preview: &mut AvatarPreview,
        (boot, state): (&Boot, &mut State),
        (canvas, now_ms): ((i32, i32), f64),
        out: &mut Vec<Quad>,
    ) -> Outcome {
        let Some(model) = preview.model.as_mut() else { return Outcome::Complete };
        let effect = model.unit.effect.id;
        let ready = effect == 0 || self.effects.load(&boot.content.avatar, &boot.gamedata, &mut state.assets, effect);
        let white = state.screen.white;
        let State { assets, compositions, .. } = state;
        let sitting = Sitting { unit: &mut model.unit, framing: &mut preview.framing, zoom: preview.zoom, canvas, now_ms };
        let surroundings = room.paint_occupied(boot, assets, white, |stage| self.portray(boot, stage, compositions, sitting), out);
        let look = &model.unit.look;
        let dressed = if look.composed.tint.is_some() { Outcome::Composing } else { Outcome::when_loaded(!look.is_waiting()) };
        surroundings.and(Outcome::when_loaded(ready)).and(dressed)
    }

    fn portray(&mut self, boot: &Boot, stage: PreviewStage, compositions: &mut Compositions, sitting: Sitting) -> Lens {
        let Sitting { unit, framing, zoom, canvas, now_ms } = sitting;
        let Some((x, y, depth)) = stage.view.screen(unit.motion.position()) else { return zoom.lens(canvas, NOTHING_SEEN) };
        if self.placeholder.is_empty() {
            self.placeholder = parse_figure(PLACEHOLDER_FIGURE);
        }
        let at = [x.round() as f32, y.round() as f32];
        let content = &boot.content.avatar;
        let body = AvatarPainter {
            painting: Painting {
                content,
                effects: self.effects.effects(content),
                gamedata: &boot.gamedata,
                assets: stage.assets,
                placeholder: &self.placeholder,
            },
            painter: stage.painter,
            scale: Scale::Large,
            compositions,
            glow: &mut self.glow,
            image: &mut self.image,
            wired: WiredLook { click_through: true, ..WiredLook::default() },
            holder: false,
            lift: 0.0,
            chooser: ChooserHighlight::default(),
        }
        .paint(&mut self.composer, unit, at, depth, now_ms);
        let seen = extent(at, body, unit);
        if unit.look.is_waiting() {
            return zoom.lens(canvas, seen);
        }
        zoom.lens(canvas, framing.follow(canvas, seen))
    }
}
