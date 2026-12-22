use std::f64::consts::PI;

use assets::furni::Planet;
use glam::DVec3;

const TEMPO: f64 = 30.0;
const DEPTH_FACTOR: f64 = 4.0;
const DEPTH_SHIFT: f64 = 0.7;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Planets {
    angles: Vec<f64>,
    offsets: Vec<DVec3>,
}

impl Planets {
    pub(super) fn step(&mut self, planets: &[Planet], scale: f64) -> u64 {
        if self.angles.len() != planets.len() {
            self.angles = vec![0.0; planets.len()];
            self.offsets = vec![DVec3::ZERO; planets.len()];
        }
        let half = scale / 2.0;
        for (index, planet) in planets.iter().enumerate() {
            self.angles[index] += planet.arc_speed * PI * 2.0 / 360.0 / TEMPO;
            let angle = self.angles[index] + planet.arc_offset * PI * 2.0 / 360.0;
            let (x, y) = (planet.radius * angle.cos(), planet.radius * angle.sin());
            let around =
                DVec3::new((x - y) * half, (y + x) * half * 0.5 - planet.height * half, -(DEPTH_FACTOR * (x + y) - DEPTH_SHIFT).trunc());
            self.offsets[index] = planet.parent.map_or(DVec3::ZERO, |parent| self.offsets[parent]) + around;
        }
        (1 << planets.len().min(31)) - 1
    }

    pub(super) fn offset(&self, layer: usize) -> Option<DVec3> {
        self.offsets.get(layer).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moons_follow_their_planet() {
        let planet = |parent, radius, arc_speed, arc_offset, height| Planet { parent, radius, arc_speed, arc_offset, height };
        let system = [planet(None, 0.0, 0.0, 0.0, 3.0), planet(Some(0), 0.5, 0.0, 0.0, 0.0), planet(Some(1), 0.25, 900.0, 0.0, 0.0)];
        let mut planets = Planets::default();
        assert_eq!(planets.step(&system, 64.0), 0b111);
        assert_eq!(planets.offset(0), Some(DVec3::new(0.0, -96.0, 0.0)));
        assert_eq!(planets.offset(1), Some(DVec3::new(16.0, -88.0, -1.0)));
        for _ in 0..5 {
            planets.step(&system, 64.0);
        }
        let moon = planets.offset(2).unwrap() - planets.offset(1).unwrap();
        assert!((moon.x + 8.0).abs() < 1e-9 && (moon.y + 4.0).abs() < 1e-9, "{moon}");
        assert_eq!(planets.offset(3), None);
    }
}
