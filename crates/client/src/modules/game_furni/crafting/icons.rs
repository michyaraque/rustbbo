use assets::gamedata::color_index;
use render::Quad;

use super::view::{Grid, INFO_ICON};
use crate::host::State;
use crate::imaging::furni_image::{FurniImages, item_class};
use crate::imaging::pet_image::place;
use crate::session::owned_furni::FurniKind;

const CELL_CENTER: [f32; 2] = [20.0, 20.0];
const INFO_SIZE: (f32, f32) = (131.0, 101.0);
const INFO_ZOOM: f32 = 2.0;
const FADED: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Available,
    Missing,
}

impl Look {
    fn opacity(self) -> f32 {
        match self {
            Self::Available => 1.0,
            Self::Missing => FADED,
        }
    }
}

struct Icon {
    name: String,
    kind: FurniKind,
    look: Look,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

impl Icon {
    fn new(name: String, kind: FurniKind, look: Look) -> Self {
        Self { name, kind, look, quads: Vec::new(), drawn: None }
    }

    fn paint(&mut self, images: &mut FurniImages, state: &mut State, center: [f32; 2]) -> bool {
        let epoch = state.assets.epoch();
        if self.drawn == Some(epoch) {
            return false;
        }
        let Some(boot) = state.boot.as_ref() else { return false };
        let Some(class) = item_class(&boot.gamedata.furnidata, self.kind.wall, self.kind.type_id, "") else { return false };
        self.quads.clear();
        images.icon(&mut state.assets, &boot.gamedata, &class, color_index(&class), center, &mut self.quads);
        for quad in &mut self.quads {
            quad.opacity = self.look.opacity();
        }
        self.drawn = (!self.quads.is_empty()).then_some(epoch);
        true
    }
}

#[derive(Default)]
pub struct Icons {
    images: FurniImages,
    grids: [Vec<Icon>; Grid::ALL.len()],
    info: Option<Icon>,
}

impl Icons {
    pub fn set(&mut self, grid: Grid, kinds: impl Iterator<Item = (FurniKind, Look)>) {
        let old = &mut self.grids[grid as usize];
        let mut index = 0;
        for (kind, look) in kinds {
            match old.get_mut(index) {
                Some(icon) if icon.kind == kind && icon.look == look => {}
                Some(icon) => *icon = Icon::new(std::mem::take(&mut icon.name), kind, look),
                None => old.push(Icon::new(grid.icon(index), kind, look)),
            }
            index += 1;
        }
        old.truncate(index);
    }

    pub fn show_info(&mut self, kind: Option<FurniKind>) {
        self.info = kind.map(|kind| Icon::new(INFO_ICON.into(), kind, Look::Available));
    }

    pub fn paint(&mut self, state: &mut State, visible: impl Fn(Grid) -> std::ops::Range<usize>) {
        for grid in Grid::ALL {
            let icons = &mut self.grids[grid as usize];
            let range = visible(grid);
            for icon in icons.iter_mut().take(range.end).skip(range.start) {
                icon.paint(&mut self.images, state, CELL_CENTER);
            }
        }
        if let Some(info) = self.info.as_mut()
            && info.paint(&mut self.images, state, [0.0, 0.0])
        {
            place(&mut info.quads, (INFO_SIZE.0 / 2.0).floor(), (INFO_SIZE.1 / 2.0).floor(), INFO_ZOOM);
        }
    }

    pub fn bitmaps(&self) -> Vec<(&str, &[Quad])> {
        let icons = self.grids.iter().flatten().chain(&self.info).filter(|icon| !icon.quads.is_empty());
        icons.map(|icon| (icon.name.as_str(), icon.quads.as_slice())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_that_do_not_change_keep_their_image() {
        let kind = |type_id| FurniKind { type_id, wall: false };
        let mut icons = Icons::default();
        icons.set(Grid::Stock, [(kind(1), Look::Available), (kind(2), Look::Available)].into_iter());
        icons.grids[Grid::Stock as usize][0].drawn = Some(4);
        icons.grids[Grid::Stock as usize][1].drawn = Some(4);
        icons.set(Grid::Stock, [(kind(1), Look::Available), (kind(2), Look::Missing), (kind(3), Look::Available)].into_iter());
        let drawn: Vec<_> = icons.grids[Grid::Stock as usize].iter().map(|icon| (icon.name.as_str(), icon.drawn)).collect();
        assert_eq!(drawn, [("stock_icon_0", Some(4)), ("stock_icon_1", None), ("stock_icon_2", None)]);
        icons.set(Grid::Stock, std::iter::empty());
        assert!(icons.grids[Grid::Stock as usize].is_empty());
    }
}
