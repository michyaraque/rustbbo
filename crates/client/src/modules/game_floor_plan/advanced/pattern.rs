use crate::modules::game_floor_plan::colors::LEVELS;

pub type Size = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Block,
    Line,
    Ell,
    Tee,
    ThickTee,
    Corner,
    Plus,
    Stairs,
    Pyramid,
    PyramidCorner,
}

const BLOCKS: [Size; 20] = [
    (2, 2),
    (3, 3),
    (4, 4),
    (5, 5),
    (6, 6),
    (7, 7),
    (8, 8),
    (9, 9),
    (10, 10),
    (12, 12),
    (15, 15),
    (20, 20),
    (25, 25),
    (3, 2),
    (5, 2),
    (5, 3),
    (10, 3),
    (10, 5),
    (15, 10),
    (20, 10),
];
const LINES: [Size; 12] = [(2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1), (8, 1), (9, 1), (10, 1), (12, 1), (15, 1), (20, 1)];
const ELLS: [Size; 5] = [(2, 2), (2, 3), (3, 2), (3, 4), (4, 5)];
const TEES: [Size; 6] = [(3, 2), (5, 2), (7, 2), (9, 2), (5, 3), (5, 4)];
const THICK_TEES: [Size; 2] = [(5, 3), (7, 4)];
const CORNERS: [Size; 4] = [(2, 2), (3, 3), (4, 4), (5, 5)];
const PLUSES: [Size; 3] = [(3, 3), (5, 5), (7, 7)];
const STAIRS: [Size; 6] = [(1, 2), (1, 3), (1, 4), (1, 5), (1, 8), (1, 10)];
const PYRAMIDS: [Size; 5] = [(5, 5), (7, 7), (9, 9), (15, 15), (21, 21)];
const PYRAMID_CORNERS: [Size; 5] = [(4, 4), (9, 9), (14, 14), (19, 19), (29, 29)];

impl Shape {
    pub const ALL: [Self; 10] = [
        Self::Block,
        Self::Line,
        Self::Ell,
        Self::Tee,
        Self::ThickTee,
        Self::Corner,
        Self::Plus,
        Self::Stairs,
        Self::Pyramid,
        Self::PyramidCorner,
    ];

    pub fn sizes(self) -> &'static [Size] {
        match self {
            Self::Block => &BLOCKS,
            Self::Line => &LINES,
            Self::Ell => &ELLS,
            Self::Tee => &TEES,
            Self::ThickTee => &THICK_TEES,
            Self::Corner => &CORNERS,
            Self::Plus => &PLUSES,
            Self::Stairs => &STAIRS,
            Self::Pyramid => &PYRAMIDS,
            Self::PyramidCorner => &PYRAMID_CORNERS,
        }
    }

    fn rise(self, (x, y): (i32, i32), (width, length): Size) -> Option<i32> {
        let flat = |is_floor: bool| is_floor.then_some(0);
        match self {
            Self::Block | Self::Line => Some(0),
            Self::Ell => flat(x == 0 || y == length - 1),
            Self::Tee => flat(y == 0 || x == width / 2),
            Self::ThickTee => flat(y == 0 || (x - width / 2).abs() <= 1),
            Self::Corner => flat(x == 0 || y == 0),
            Self::Plus => flat(x == width / 2 || y == length / 2),
            Self::Stairs => Some(y),
            Self::Pyramid => Some(x.min(y).min(width - 1 - x).min(length - 1 - y)),
            Self::PyramidCorner => Some(width - 1 - x.max(y)),
        }
    }

    pub fn pattern(self, size: Size) -> Pattern {
        let rows: Vec<Vec<_>> = (0..size.1).map(|y| (0..size.0).map(|x| self.rise((x, y), size)).collect()).collect();
        let base = match self {
            Self::Stairs => Base::FirstStep,
            Self::Pyramid | Self::PyramidCorner => Base::Peak(rows.iter().flatten().flatten().copied().max().unwrap_or(0)),
            _ => Base::Chosen,
        };
        Pattern { rows, base }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Chosen,
    FirstStep,
    Peak(i32),
    Ground,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    rows: Vec<Vec<Option<i32>>>,
    base: Base,
}

impl Pattern {
    pub fn copied(rows: Vec<Vec<Option<i32>>>) -> Self {
        Self { rows, base: Base::Ground }
    }

    pub fn size(&self) -> Size {
        (self.rows.first().map_or(0, Vec::len) as i32, self.rows.len() as i32)
    }

    pub fn goes_down(&self) -> bool {
        matches!(self.base, Base::FirstStep | Base::Peak(_))
    }

    pub fn turn(&mut self) {
        let (width, length) = self.size();
        let at = |x: i32, y: i32| self.rows[y as usize][x as usize];
        self.rows = (0..width).map(|x| (0..length).rev().map(|y| at(x, y)).collect()).collect();
    }

    pub fn tiles(&self, chosen: i32, (left, top): (i32, i32)) -> impl Iterator<Item = ((i32, i32), i32)> {
        let settle = move |height: i32| match self.base {
            Base::Chosen => chosen,
            Base::FirstStep | Base::Peak(_) if chosen == 0 => (height + 1).min(LEVELS - 1),
            Base::FirstStep => (chosen - height).max(0),
            Base::Peak(peak) => (chosen - peak + height).max(0),
            Base::Ground => height,
        };
        (top..)
            .zip(&self.rows)
            .flat_map(move |(y, row)| (left..).zip(row).filter_map(move |(x, height)| Some(((x, y), settle((*height)?)))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pattern: &Pattern, chosen: i32) -> Vec<String> {
        let (width, length) = pattern.size();
        let mut rows = vec![vec!['.'; width as usize]; length as usize];
        for ((x, y), height) in pattern.tiles(chosen, (0, 0)) {
            rows[y as usize][x as usize] = char::from_digit(height as u32, 36).unwrap();
        }
        rows.into_iter().map(|row| row.into_iter().collect()).collect()
    }

    #[test]
    fn each_shape_has_its_form() {
        let drawn = |shape: Shape, size| picture(&shape.pattern(size), 0);
        assert_eq!(drawn(Shape::Ell, (2, 3)), ["0.", "0.", "00"]);
        assert_eq!(drawn(Shape::Tee, (5, 2)), ["00000", "..0.."]);
        assert_eq!(drawn(Shape::ThickTee, (7, 4))[1], "..000..");
        assert_eq!(drawn(Shape::Corner, (3, 3)), ["000", "0..", "0.."]);
        assert_eq!(drawn(Shape::Plus, (3, 3)), [".0.", "000", ".0."]);
        assert_eq!(drawn(Shape::Pyramid, (5, 5)), ["11111", "12221", "12321", "12221", "11111"]);
        assert_eq!(drawn(Shape::PyramidCorner, (4, 4)), ["4321", "3321", "2221", "1111"]);
    }

    #[test]
    fn stairs_go_down_from_the_chosen_height_and_up_from_one_without_it() {
        let mut stairs = Shape::Stairs.pattern((1, 3));
        assert_eq!(picture(&stairs, 5), ["5", "4", "3"]);
        assert_eq!(picture(&stairs, LEVELS - 1), ["t", "s", "r"]);
        assert_eq!(picture(&stairs, 1), ["1", "0", "0"], "the ground is the lowest");
        assert_eq!(picture(&stairs, 0), ["1", "2", "3"]);
        stairs.turn();
        assert_eq!(picture(&stairs, 5), ["345"]);
        assert!(stairs.goes_down() && !Shape::Block.pattern((2, 2)).goes_down());
    }

    #[test]
    fn the_peak_of_a_pyramid_is_at_the_chosen_height() {
        assert_eq!(picture(&Shape::Pyramid.pattern((5, 5)), 7), ["55555", "56665", "56765", "56665", "55555"]);
        assert_eq!(picture(&Shape::PyramidCorner.pattern((4, 4)), 2), ["2100", "1100", "0000", "0000"]);
        let largest = picture(&Shape::PyramidCorner.pattern((29, 29)), 0);
        assert!(largest[0].starts_with('t') && largest[28].ends_with('1'));
    }

    #[test]
    fn what_is_copied_keeps_its_heights_and_four_turns_leave_it_as_it_was() {
        let copied = Pattern::copied(vec![vec![Some(7), None], vec![Some(1), Some(2)], vec![None, Some(3)]]);
        assert_eq!(picture(&copied, 20), ["7.", "12", ".3"]);
        let mut turned = copied.clone();
        turned.turn();
        assert_eq!(picture(&turned, 0), [".17", "32."]);
        for _ in 0..3 {
            turned.turn();
        }
        assert_eq!(turned, copied);
    }

    #[test]
    fn every_shape_has_sizes_that_are_not_repeated() {
        for shape in Shape::ALL {
            let sizes = shape.sizes();
            assert!(!sizes.is_empty() && sizes.iter().enumerate().all(|(at, size)| !sizes[..at].contains(size)), "{shape:?}");
        }
    }
}
