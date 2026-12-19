const COLUMNS: usize = 10;
pub const CELL_SIZE: i32 = 18;
pub const GAP: i32 = 3;
pub const SELECTED_BORDER: u32 = 0xFFFF_FFFF;
pub const BORDER: u32 = 0xFF55_5555;
pub const SELECTED_INNER: u32 = 0xFF00_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub colors: Vec<u32>,
    pub color: u32,
}

impl Palette {
    pub fn new(colors: Vec<u32>) -> Self {
        let color = colors.first().copied().unwrap_or(0);
        Self { colors, color }
    }

    pub fn columns(&self) -> usize {
        COLUMNS.min(self.colors.len()).max(1)
    }

    pub fn rows(&self) -> usize {
        self.colors.len().div_ceil(self.columns())
    }

    pub fn width(&self) -> i32 {
        let columns = self.columns() as i32;
        columns * CELL_SIZE + (columns - 1) * GAP
    }

    pub fn height(&self) -> i32 {
        let rows = self.rows() as i32;
        rows * CELL_SIZE + (rows - 1).max(0) * GAP
    }

    pub fn cell(&self, index: usize) -> (i32, i32) {
        let step = CELL_SIZE + GAP;
        ((index % self.columns()) as i32 * step, (index / self.columns()) as i32 * step)
    }

    pub fn set_color(&mut self, color: u32) {
        self.color = if self.colors.contains(&color) { color } else { self.colors.first().copied().unwrap_or(0) };
    }

    pub fn select(&mut self, index: usize) -> bool {
        let Some(&color) = self.colors.get(index) else { return false };
        self.color = color;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_lays_out_ten_columns_and_falls_back_to_the_first_colour() {
        let mut p = Palette::new((0..12).collect());
        assert_eq!((p.columns(), p.rows(), p.width(), p.height()), (10, 2, 207, 39));
        assert_eq!(p.cell(11), (21, 21));
        p.set_color(99);
        assert_eq!(p.color, 0);
        assert!(p.select(5) && !p.select(12));
        assert_eq!(p.color, 5);
        let small = Palette::new(vec![1, 2, 3]);
        assert_eq!((small.width(), small.height()), (60, 18));
    }
}
