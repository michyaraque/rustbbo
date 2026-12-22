#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Location {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

impl Location {
    pub fn flat(x: impl Into<i64>, y: impl Into<i64>) -> Self {
        Self { x: x.into(), y: y.into(), z: 0 }
    }

    pub(crate) fn distance_to(self, other: Self) -> i64 {
        (other.x - self.x).abs() + (other.y - self.y).abs() + (other.z - self.z).abs()
    }

    pub(crate) fn is_within(self, other: Self, distance: i64) -> bool {
        let (x, y) = ((other.x - self.x).abs(), (other.y - self.y).abs());
        x <= distance && y <= distance && x.saturating_mul(x).saturating_add(y.saturating_mul(y)) < distance.saturating_mul(distance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_excludes_its_own_edge() {
        let origin = Location::default();
        assert!(origin.is_within(Location::flat(3, 3), 5));
        assert!(!origin.is_within(Location::flat(3, 4), 5));
        assert!(!origin.is_within(Location::flat(6, 0), 5));
    }
}
