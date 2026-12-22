use assets::library::AssetFrame;

pub(super) const SHORE_TAG: &str = "shore";
const BORDERS: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Cut {
    Outer,
    #[default]
    Straight,
    Inner,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Border {
    first: Cut,
    second: Cut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strip {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shore {
    pub source: AssetFrame,
    pub strips: Vec<Strip>,
    pub serial: u64,
    cut: Option<ShoreCut>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShoreCut {
    pub(super) state: i32,
    pub(super) area: (usize, usize),
    pub(super) size: i32,
    pub(super) source: AssetFrame,
}

struct Mask {
    width: usize,
    height: usize,
    solid: Vec<bool>,
}

#[derive(Clone, Copy)]
enum Flip {
    None,
    Horizontal,
    Vertical,
    Both,
}

impl Mask {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, solid: vec![false; width * height] }
    }

    fn size(&self) -> (f64, f64) {
        (self.width as f64, self.height as f64)
    }

    fn set(&mut self, x: f64, y: f64, solid: bool) {
        let (width, height) = self.size();
        let index = y * width + x;
        if x < 0.0 || y < 0.0 || x >= width || y >= height || index.fract() != 0.0 {
            return;
        }
        if let Some(pixel) = self.solid.get_mut(index as usize) {
            *pixel = solid;
        }
    }

    fn clear_right_of(&mut self, x: f64, height: f64) {
        let columns = (x.max(0.0) as usize).min(self.width)..self.width;
        let rows = (height.max(0.0).ceil() as usize).min(self.height);
        for row in self.solid.chunks_exact_mut(self.width.max(1)).take(rows) {
            row[columns.clone()].fill(false);
        }
    }

    fn fill_top_left(&mut self, from: (f64, f64), solid: bool) {
        let ((mut x, mut bottom), mut step) = (from, 1);
        while bottom >= 0.0 {
            let mut y = bottom;
            while y >= 0.0 {
                self.set(x, y, solid);
                y -= 1.0;
            }
            step += 1;
            if step >= 2 {
                bottom -= 1.0;
                step = 0;
            }
            x += 1.0;
        }
    }

    fn fill_bottom_right(&mut self, from: (f64, f64), solid: bool) {
        let (width, _) = self.size();
        let (mut left, mut y) = from;
        while left < width {
            let mut x = left;
            while x < width {
                self.set(x, y, solid);
                x += 1.0;
            }
            y -= 1.0;
            left += 2.0;
        }
    }

    fn left(size: (usize, usize), scale: f64, outer: Cut, inner: Cut) -> Self {
        let mut mask = Self::new(size.0, size.1);
        let (width, height) = mask.size();
        mask.fill_top_left((width / 2.0, height / 2.0 - 1.0), true);
        let top = height / 2.0 - scale / 2.0;
        match outer {
            Cut::Outer => {}
            Cut::Straight => mask.fill_top_left((width / 2.0, top - 1.0), false),
            Cut::Inner => mask.clear_right_of(width / 2.0, top),
        }
        if inner == Cut::Inner {
            mask.clear_right_of(width / 2.0 + scale / 2.0, height / 2.0);
        }
        mask
    }

    fn right(size: (usize, usize), scale: f64, inner: Cut, outer: Cut) -> Self {
        let mut mask = Self::new(size.0, size.1);
        let (width, height) = mask.size();
        mask.fill_bottom_right((width / 2.0 + 1.0, height / 2.0 - 1.0), true);
        let side = width / 2.0 + scale;
        match outer {
            Cut::Outer => {}
            Cut::Straight => mask.fill_bottom_right((side + 1.0, height / 2.0 - 1.0), false),
            Cut::Inner => mask.clear_right_of(side, height / 2.0),
        }
        if inner == Cut::Inner {
            mask.clear_right_of(width / 2.0 + scale / 2.0, height / 2.0 - scale / 4.0);
        }
        mask
    }

    fn cover(&mut self, other: &Self, flip: Flip) {
        for y in 0..self.height {
            for x in 0..self.width {
                let (right, bottom) = (self.width - 1 - x, self.height - 1 - y);
                let (from_x, from_y) = match flip {
                    Flip::None => (x, y),
                    Flip::Horizontal => (right, y),
                    Flip::Vertical => (x, bottom),
                    Flip::Both => (right, bottom),
                };
                self.solid[y * self.width + x] |= other.solid[from_y * self.width + from_x];
            }
        }
    }

    fn strips(&self, out: &mut Vec<Strip>) {
        out.clear();
        for (y, row) in self.solid.chunks_exact(self.width.max(1)).enumerate() {
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let strip = Strip { x: x as u16, y: y as u16, width: run.len() as u16, height: 1 };
                x += run.len();
                if !run[0] {
                    continue;
                }
                match out.iter_mut().rev().find(|s| s.x == strip.x && s.width == strip.width && s.y + s.height == strip.y) {
                    Some(above) => above.height += 1,
                    None => out.push(strip),
                }
            }
        }
    }
}

fn border_mask(size: (usize, usize), scale: f64, index: usize, border: Border, into: &mut Mask) {
    let Border { first, second } = border;
    let left = matches!(index, 0 | 3 | 4 | 7);
    let flip = [Flip::None, Flip::None, Flip::Vertical, Flip::Vertical, Flip::Both, Flip::Both, Flip::Horizontal, Flip::Horizontal][index];
    let (outer, inner) = if matches!(index, 0 | 4 | 2 | 6) { (first, second) } else { (second, first) };
    if inner == Cut::Outer {
        return;
    }
    let mask = if left { Mask::left(size, scale, outer, inner) } else { Mask::right(size, scale, inner, outer) };
    into.cover(&mask, flip);
}

struct Surroundings {
    columns: usize,
    rows: usize,
    water: Vec<bool>,
}

impl Surroundings {
    fn new(state: i32, (width, length): (usize, usize)) -> Self {
        let (columns, rows) = (width + 2, length + 2);
        let mut around = Self { columns, rows, water: vec![false; columns * rows] };
        for y in 1..rows - 1 {
            for x in 1..columns - 1 {
                around.water[y * columns + x] = true;
            }
        }
        let mut bits = state.max(0);
        let mut next = |around: &mut Self, x: usize, y: usize| {
            around.water[y * columns + x] |= bits & 1 != 0;
            bits >>= 1;
        };
        for x in (0..columns).rev() {
            next(&mut around, x, rows - 1);
        }
        for y in (1..rows - 1).rev() {
            next(&mut around, columns - 1, y);
            next(&mut around, 0, y);
        }
        for x in (0..columns).rev() {
            next(&mut around, x, 0);
        }
        around
    }

    fn at(&self, (x, y): (usize, usize)) -> bool {
        self.water[y * self.columns + x]
    }

    fn cut(&self, inside: (usize, usize), outside: (usize, usize)) -> Cut {
        match (self.at(inside), self.at(outside)) {
            (_, true) => Cut::Inner,
            (false, false) => Cut::Outer,
            (true, false) => Cut::Straight,
        }
    }

    fn borders(&self) -> Vec<Option<Border>> {
        let (right, bottom) = (self.columns - 1, self.rows - 1);
        let mut borders = Vec::with_capacity(2 * (right + bottom));
        let mut add = |tile: (usize, usize), first: [(usize, usize); 2], second: [(usize, usize); 2]| {
            let border = Border { first: self.cut(first[0], first[1]), second: self.cut(second[0], second[1]) };
            borders.push((!self.at(tile)).then_some(border));
        };
        for x in 1..right {
            add((x, 0), [(x - 1, 1), (x - 1, 0)], [(x + 1, 1), (x + 1, 0)]);
        }
        for y in 1..bottom {
            add((right, y), [(right - 1, y - 1), (right, y - 1)], [(right - 1, y + 1), (right, y + 1)]);
        }
        for x in (1..right).rev() {
            add((x, bottom), [(x + 1, bottom - 1), (x + 1, bottom)], [(x - 1, bottom - 1), (x - 1, bottom)]);
        }
        for y in (1..bottom).rev() {
            add((0, y), [(1, y + 1), (0, y + 1)], [(1, y - 1), (0, y - 1)]);
        }
        borders
    }
}

impl Shore {
    pub(super) fn update(&mut self, cut: ShoreCut) {
        if self.cut == Some(cut) {
            return;
        }
        self.cut = Some(cut);
        self.source = cut.source;
        self.serial += 1;
        let size = (usize::from(cut.source.w), usize::from(cut.source.h));
        let mut mask = Mask::new(size.0, size.1);
        let borders = Surroundings::new(cut.state, cut.area).borders();
        for (index, border) in borders.iter().enumerate().take(BORDERS) {
            if let Some(border) = border {
                border_mask(size, f64::from(cut.size), index, *border, &mut mask);
            }
        }
        mask.strips(&mut self.strips);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: AssetFrame =
        AssetFrame { x: 10, y: 20, w: 186, h: 100, reg_x: 93, reg_y: 34, flip_h: false, flip_v: false, uses_palette: false };

    fn shore(state: i32) -> Shore {
        let mut shore = Shore::default();
        shore.update(ShoreCut { state, area: (2, 2), size: 64, source: SOURCE });
        shore
    }

    fn area(shore: &Shore) -> usize {
        shore.strips.iter().map(|s| usize::from(s.width) * usize::from(s.height)).sum()
    }

    #[test]
    fn water_alone_has_its_whole_shore_and_none_when_surrounded() {
        let alone = shore(0);
        assert!(alone.strips.iter().all(|s| s.x + s.width <= SOURCE.w && s.y + s.height <= SOURCE.h));
        assert!(area(&alone) > 1000);
        assert!(shore(0xFFF).strips.is_empty());
    }

    #[test]
    fn neighbours_take_their_border_away_and_repeated_data_keeps_the_cut() {
        let mut one = shore(0b0110);
        assert!(area(&one) < area(&shore(0)));
        let serial = one.serial;
        one.update(ShoreCut { state: 0b0110, area: (2, 2), size: 64, source: SOURCE });
        assert_eq!(one.serial, serial);
        one.update(ShoreCut { state: 0, area: (2, 2), size: 64, source: SOURCE });
        assert_eq!((one.serial, area(&one)), (serial + 1, area(&shore(0))));
    }

    #[test]
    fn pixels_between_columns_are_left_untouched() {
        let mut mask = Mask::new(3, 2);
        mask.set(0.5, 0.0, true);
        assert!(mask.solid.iter().all(|solid| !solid));
        mask.set(0.0, 1.0, true);
        assert!(mask.solid[3]);
    }
}
