use assets::gamedata::color_index;
use proto::messages::{RecolorUpdate, StuffData, StuffValues};
use render::{Clip, Quad};

use super::data::recolored;
use crate::host::State;
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::imaging::image_box;
use crate::modules::game_furni::Furni;

const SIZE: (i32, i32) = (106, 122);

#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    class: Box<str>,
    direction: i32,
    data: StuffData,
}

impl Subject {
    pub fn of(furni: &Furni) -> Self {
        Self { class: furni.class.clone(), direction: furni.object.direction, data: furni.object.data.clone() }
    }
}

#[derive(Default)]
pub struct Preview {
    images: FurniImages,
    values: Option<StuffValues>,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

fn update(color: u32) -> RecolorUpdate {
    let [_, red, green, blue] = color.to_be_bytes().map(i16::from);
    RecolorUpdate { furni_ids: Vec::new(), red, green, blue }
}

fn centre(quads: &mut [Quad]) {
    let Some([left, top, right, bottom]) = image_box::extent(quads) else { return };
    let start = |room: i32, size: f32| ((room - size as i32 + 1).div_euclid(2)) as f32;
    let (x, y) = (start(SIZE.0, right - left) - left, start(SIZE.1, bottom - top) - top);
    let clip = Clip::Rect { x: 0.0, y: 0.0, w: SIZE.0 as f32, h: SIZE.1 as f32 };
    for quad in quads {
        *quad = quad.translated(x, y).clip(clip);
    }
}

impl Preview {
    pub fn show(&mut self, subject: &Subject, color: u32) {
        self.values = Some(recolored(&subject.data, &update(color)).values);
        self.drawn = None;
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn paint(&mut self, state: &mut State, subject: &Subject) {
        let epoch = state.assets.epoch();
        if self.drawn == Some(epoch) {
            return;
        }
        let Some(boot) = state.boot.as_ref() else { return };
        self.quads.clear();
        let look = FurniLook { class: &subject.class, state: subject.data.state_number(), color: color_index(&subject.class) };
        self.images.oriented_guild(
            &mut state.assets,
            &boot.gamedata,
            look,
            subject.direction,
            self.values.as_ref(),
            None,
            [0.0, 0.0],
            &mut self.quads,
        );
        centre(&mut self.quads);
        self.drawn = (!self.quads.is_empty()).then_some(epoch);
    }
}

#[cfg(test)]
mod tests {
    use render::TexRect;

    use super::*;

    #[test]
    fn odd_margins_round_towards_the_far_edge() {
        let mut quads = [Quad::sprite(TexRect { w: 41, h: 60, ..TexRect::default() }, -8.0, 4.0, false)];
        centre(&mut quads);
        assert_eq!(quads[0].origin, [33.0, 31.0]);
    }

    #[test]
    fn updates_carry_every_channel() {
        let update = update(0xFF8001);
        assert_eq!((update.red, update.green, update.blue), (255, 128, 1));
    }
}
