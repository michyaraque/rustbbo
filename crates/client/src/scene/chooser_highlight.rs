use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter};

use super::holder_highlight::{chain, compose};
use crate::engine::pick::Target;

const fn hovered(alpha: f32) -> ColorMatrix {
    ColorMatrix([1.0, 0.0, 0.0, 0.0, 39.0, 0.0, 1.0, 0.0, 0.0, 152.0, 0.0, 0.0, 1.0, 0.0, 117.0, 0.0, 0.0, 0.0, alpha, 0.0])
}

const HOVERED_OBJECT: ColorMatrix = hovered(1.0);
const HOVERED_AVATAR: ColorMatrix = hovered(0.8);
const CHOSEN: ColorMatrix =
    ColorMatrix([0.92, 0.0, 0.0, 0.0, 80.0, 0.0, 0.92, 0.0, 0.0, 80.0, 0.0, 0.0, 0.92, 0.0, 80.0, 0.0, 0.0, 0.0, 0.92, 0.0]);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChooserHighlight {
    pub hovered: Option<Target>,
    pub chosen: Option<Target>,
}

fn then(existing: Option<Filter>, matrix: ColorMatrix) -> Filter {
    let plain = |before| Filter { before: Some(before), glow: None, after: [None; MAX_AFTER] };
    match existing {
        None => plain(matrix),
        Some(filter) if filter.glow.is_none() => plain(chain(&filter).map_or(matrix, |first| compose(&first, &matrix))),
        Some(mut filter) => {
            if let Some(slot) = filter.after.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(matrix);
            }
            filter
        }
    }
}

impl ChooserHighlight {
    pub fn over_object(self, target: Target, mut filter: Option<Filter>) -> Option<Filter> {
        if self.chosen == Some(target) {
            filter = Some(then(filter, CHOSEN));
        }
        if self.hovered == Some(target) {
            filter = Some(then(filter, HOVERED_OBJECT));
        }
        filter
    }

    pub fn over_avatar(self, index: i32, filter: Option<Filter>) -> Option<Filter> {
        if self.hovered == Some(Target::Unit(index)) { Some(then(filter, HOVERED_AVATAR)) } else { filter }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hovered_and_the_chosen_object_change() {
        let highlight = ChooserHighlight { hovered: Some(Target::Unit(3)), chosen: Some(Target::Furni(7)) };
        assert_eq!(highlight.over_object(Target::Furni(8), None), None);
        assert_eq!(highlight.over_object(Target::WallItem(7), None), None);
        assert_eq!(highlight.over_object(Target::Furni(7), None).and_then(|f| f.before), Some(CHOSEN));
        assert_eq!(highlight.over_avatar(3, None).and_then(|f| f.before), Some(HOVERED_AVATAR));
        assert_eq!(highlight.over_avatar(4, None), None);
    }

    #[test]
    fn a_hovered_choice_adds_both_colours() {
        let both = ChooserHighlight { hovered: Some(Target::Furni(7)), chosen: Some(Target::Furni(7)) };
        let matrix = both.over_object(Target::Furni(7), None).and_then(|f| f.before).unwrap();
        assert_eq!((matrix.0[4], matrix.0[9], matrix.0[18]), (119.0, 232.0, 0.92));
    }
}
