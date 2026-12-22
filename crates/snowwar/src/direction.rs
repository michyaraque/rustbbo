use crate::tables::{BASE_VECTOR_X, BASE_VECTOR_Y, COMPONENT_ANGLES};

const FULL_CIRCLE: i32 = 360;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction8 {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Direction8 {
    const ALL: [Self; 8] =
        [Self::North, Self::NorthEast, Self::East, Self::SouthEast, Self::South, Self::SouthWest, Self::West, Self::NorthWest];

    pub fn from_index(index: i32) -> Option<Self> {
        usize::try_from(index).ok().and_then(|index| Self::ALL.get(index)).copied()
    }

    fn wrapped(index: i32) -> Self {
        Self::ALL[(index & 7) as usize]
    }

    pub fn index(self) -> i32 {
        self as i32
    }

    pub fn rotated(self, steps: i32) -> Self {
        Self::wrapped(self.index() + steps)
    }

    pub fn opposite(self) -> Self {
        self.rotated(4)
    }

    pub fn unit(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        }
    }

    pub fn degrees(self) -> i32 {
        self.index() * 45
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Direction360(i32);

impl Direction360 {
    pub fn new(degrees: i32) -> Self {
        Self(normalized(degrees))
    }

    pub fn from_components(x: i64, y: i64) -> Self {
        Self(angle_from_components(x, y))
    }

    pub fn degrees(self) -> i32 {
        self.0
    }

    pub fn normalized(self) -> Self {
        Self::new(self.0)
    }

    pub fn direction8(self) -> Direction8 {
        Direction8::wrapped(normalized(self.0 - 22) / 45 + 1)
    }

    pub fn base_vector(self) -> (i64, i64) {
        let component = |table: &[i16]| usize::try_from(self.0).ok().and_then(|index| table.get(index)).map_or(0, |v| i64::from(*v));
        (component(&BASE_VECTOR_X), component(&BASE_VECTOR_Y))
    }
}

fn normalized(degrees: i32) -> i32 {
    match degrees {
        FULL_CIRCLE.. => degrees % FULL_CIRCLE,
        0.. => degrees,
        _ => FULL_CIRCLE + degrees % FULL_CIRCLE,
    }
}

fn component_angle(numerator: i64, denominator: i64) -> i32 {
    let denominator = if denominator == 0 { 1 } else { denominator };
    let ratio = (numerator * 256 / denominator).unsigned_abs().min(255);
    i32::from(COMPONENT_ANGLES[ratio as usize])
}

fn angle_from_components(x: i64, y: i64) -> i32 {
    if x.abs() <= y.abs() {
        let angle = component_angle(x, y);
        match (y < 0, x > 0) {
            (true, true) => angle,
            (true, false) => FULL_CIRCLE - angle,
            (false, true) => 180 - angle,
            (false, false) => 180 + angle,
        }
    } else {
        let angle = component_angle(y, x);
        match (y < 0, x > 0) {
            (true, true) => 90 - angle,
            (true, false) => 270 + angle,
            (false, true) => 90 + angle,
            (false, false) => 270 - angle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_become_the_eight_directions() {
        for direction in Direction8::ALL {
            let (x, y) = direction.unit();
            assert_eq!(Direction360::from_components(i64::from(x) * 3200, i64::from(y) * 3200).direction8(), direction);
            assert_eq!(Direction360::new(direction.degrees()).direction8(), direction);
            assert_eq!(direction.opposite().opposite(), direction);
        }
    }

    #[test]
    fn angles_wrap_around() {
        assert_eq!(Direction360::new(725).degrees(), 5);
        assert_eq!(Direction360::new(-10).degrees(), 350);
        assert_eq!(Direction8::from_index(8), None);
    }
}
