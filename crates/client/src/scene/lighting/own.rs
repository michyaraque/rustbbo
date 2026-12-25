use glam::DVec3;

use super::Lights;
use crate::engine::pick::Target;
use crate::host::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Tile(i32, i32),
    Object(Target),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnLamp {
    pub seed: u32,
    pub on: Holder,
    pub color: [f32; 3],
    pub strength: f32,
    pub reach: f32,
    pub height: f32,
    pub flicker: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Air {
    pub ambient: Option<[f32; 3]>,
    pub lamps: Option<f32>,
    pub halo: Option<f32>,
    pub brightness: Option<f32>,
    pub contrast: Option<f32>,
    pub saturation: Option<f32>,
    pub tint: Option<[f32; 3]>,
    pub vignette: Option<f32>,
}

fn tremble(seed: u32, seconds: f64) -> f32 {
    let turn = f64::from(seed) * 1.7;
    let wave = (seconds * 9.1 + turn).sin() * 0.5 + (seconds * 15.7 + turn * 2.3).sin() * 0.3 + (seconds * 4.3 + turn * 0.7).sin() * 0.2;
    (0.5 + wave * 0.5) as f32
}

impl OwnLamp {
    fn place(&self, state: &State) -> Option<DVec3> {
        let view = state.room.as_ref()?;
        let up = DVec3::Z * f64::from(self.height);
        Some(
            up + match self.on {
                Holder::Tile(x, y) => DVec3::new(f64::from(x), f64::from(y), view.floor_z(x, y)),
                Holder::Object(target) if state.dressing.hides(target) => return None,
                Holder::Object(Target::Unit(index)) => state.units.map.get(&index)?.motion.position(),
                Holder::Object(Target::Furni(id)) => state.furni.floor.get(&id)?.motion.position(),
                Holder::Object(Target::WallItem(id)) => state.furni.wall.get(&id)?.front?,
            },
        )
    }
}

pub fn turn_on(lights: &mut Lights, state: &State, seconds: f64) {
    for lamp in &state.dressing.lamps {
        if let Some(at) = lamp.place(state) {
            let strength = lamp.strength * (1.0 - lamp.flicker * tremble(lamp.seed, seconds));
            lights.place(lamp.seed, at, lamp.color.map(|channel| channel * strength), lamp.reach);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flame_never_leaves_its_limits_and_no_two_are_alike() {
        let moments = || (0..500).map(|step| f64::from(step) * 0.05);
        assert!(moments().all(|seconds| (0.0..=1.0).contains(&tremble(3, seconds))));
        assert!(moments().any(|seconds| (tremble(3, seconds) - tremble(4, seconds)).abs() > 0.3));
    }
}
