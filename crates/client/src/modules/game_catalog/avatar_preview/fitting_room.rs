use render::Quad;

use super::AvatarPreview;
use super::camera::{Framing, Zoom};
use crate::engine::compose::Compositions;
use crate::host::{Boot, State};
use crate::imaging::still::Outcome;
use crate::modules::game_avatar::Unit;
use crate::scene::avatar_stage::AvatarStage;
use crate::scene::preview::{Lens, PreviewStage, RoomPreview};

#[derive(Default)]
pub struct FittingRoom {
    stage: AvatarStage,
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
        let ready = self.stage.load_effect(boot, &mut state.assets, model.unit.effect.id);
        let white = state.screen.white;
        let State { assets, compositions, .. } = state;
        let sitting = Sitting { unit: &mut model.unit, framing: &mut preview.framing, zoom: preview.zoom, canvas, now_ms };
        let surroundings = room.paint_occupied(boot, assets, white, |stage| self.portray(boot, stage, compositions, sitting), out);
        surroundings.and(Outcome::when_loaded(ready)).and(AvatarStage::is_dressed(&model.unit))
    }

    fn portray(&mut self, boot: &Boot, stage: PreviewStage, compositions: &mut Compositions, sitting: Sitting) -> Lens {
        let Sitting { unit, framing, zoom, canvas, now_ms } = sitting;
        let seen = self.stage.portray(boot, stage, compositions, unit, now_ms);
        zoom.lens(canvas, if unit.look.is_waiting() { seen } else { framing.follow(canvas, seen) })
    }
}
