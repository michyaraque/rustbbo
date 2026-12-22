use super::spiral;

const RADIUS: i32 = 10;
const SMALL_RADIUS: i32 = 5;
const SIDE: usize = RADIUS as usize * 2 + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    #[default]
    Small,
    Big,
}

impl Size {
    pub fn radius(self) -> i32 {
        match self {
            Self::Small => SMALL_RADIUS,
            Self::Big => RADIUS,
        }
    }

    pub fn side(self) -> i32 {
        self.radius() * 2 + 1
    }

    pub fn other(self) -> Self {
        match self {
            Self::Small => Self::Big,
            Self::Big => Self::Small,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floor {
    cells: [[bool; SIDE]; SIDE],
}

impl Default for Floor {
    fn default() -> Self {
        Self { cells: [[false; SIDE]; SIDE] }
    }
}

impl Floor {
    pub fn parse(params: &[i32]) -> Self {
        let mut floor = Self::default();
        for tile in spiral::parse(params, SIDE) {
            floor.set(tile, true);
        }
        floor
    }

    pub fn params(&self) -> Vec<i32> {
        spiral::encode(SIDE, |tile| self.is_occupied(tile))
    }

    pub fn is_occupied(&self, (x, y): (i32, i32)) -> bool {
        self.cells.get((x + RADIUS) as usize).and_then(|column| column.get((y + RADIUS) as usize)).copied().unwrap_or(false)
    }

    pub fn set(&mut self, (x, y): (i32, i32), occupied: bool) {
        if let Some(cell) = self.cells.get_mut((x + RADIUS) as usize).and_then(|column| column.get_mut((y + RADIUS) as usize)) {
            *cell = occupied;
        }
    }

    pub fn fits(&self, size: Size) -> bool {
        let inside = -size.radius()..=size.radius();
        (-RADIUS..=RADIUS).all(|x| (-RADIUS..=RADIUS).all(|y| (inside.contains(&x) && inside.contains(&y)) || !self.is_occupied((x, y))))
    }
}
