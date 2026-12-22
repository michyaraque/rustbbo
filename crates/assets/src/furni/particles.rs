use serde::Deserialize;
use serde_json::Value;

use super::num;

const DEFAULT_OFFSET_Y: f64 = 10.0;
const DEFAULT_BURST_PULSE: f64 = 1.0;
const DEFAULT_BLEND: f64 = 1.0;
const BLACK: u32 = 0xFF_00_00_00;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmissionShape {
    Cone,
    Plane,
    #[serde(other)]
    Sphere,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleKind {
    pub life_time: f64,
    pub fades: bool,
    pub frames: Vec<Box<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    pub id: i32,
    pub sprite: Option<usize>,
    pub max_particles: usize,
    pub particles_per_frame: usize,
    pub burst_pulse: i32,
    pub fuse_time: i32,
    pub force: f64,
    pub direction: f64,
    pub gravity: f64,
    pub air_friction: f64,
    pub energy: f64,
    pub shape: EmissionShape,
    pub particles: Vec<ParticleKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleSystem {
    pub size: i32,
    pub canvas: Option<usize>,
    pub offset_y: f64,
    pub blend: f64,
    pub background: u32,
    pub emitters: Vec<Emitter>,
}

fn number(value: &Value, key: &str) -> f64 {
    num(value.get(key)).unwrap_or(0.0)
}

fn index(value: &Value, key: &str) -> Option<usize> {
    num(value.get(key)).filter(|index| *index >= 0.0).map(|index| index as usize)
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn particle_kind(value: &Value) -> ParticleKind {
    ParticleKind {
        life_time: number(value, "lifeTime"),
        fades: value.get("fade").and_then(Value::as_bool) == Some(true),
        frames: list(value, "frames").iter().filter_map(Value::as_str).map(Box::from).collect(),
    }
}

fn emitter(value: &Value) -> Option<Emitter> {
    let simulation = value.get("simulation")?;
    let shape = simulation.get("shape").and_then(|shape| EmissionShape::deserialize(shape).ok()).unwrap_or(EmissionShape::Sphere);
    Some(Emitter {
        id: number(value, "id") as i32,
        sprite: index(value, "spriteId"),
        max_particles: index(value, "maxNumParticles").unwrap_or(0),
        particles_per_frame: index(value, "particlesPerFrame").unwrap_or(0),
        burst_pulse: num(value.get("burstPulse")).unwrap_or(DEFAULT_BURST_PULSE).max(1.0) as i32,
        fuse_time: number(value, "fuseTime") as i32,
        force: number(simulation, "force"),
        direction: number(simulation, "direction"),
        gravity: number(simulation, "gravity"),
        air_friction: number(simulation, "airFriction"),
        energy: number(simulation, "energy"),
        shape,
        particles: list(value, "particles").iter().map(particle_kind).collect(),
    })
}

fn background(system: &Value) -> u32 {
    let color = system.get("bgColor").and_then(Value::as_str).filter(|color| !color.is_empty());
    color.map_or(BLACK, |color| u32::from_str_radix(color, 16).unwrap_or_default())
}

pub(super) fn particle_systems(logic: Option<&Value>) -> Vec<ParticleSystem> {
    let Some(logic) = logic else { return Vec::new() };
    list(logic, "particleSystems")
        .iter()
        .map(|system| ParticleSystem {
            size: number(system, "size") as i32,
            canvas: index(system, "canvasId"),
            offset_y: num(system.get("offsetY")).unwrap_or(DEFAULT_OFFSET_Y),
            blend: num(system.get("blend")).unwrap_or(DEFAULT_BLEND).min(1.0),
            background: background(system),
            emitters: list(system, "emitters").iter().filter_map(emitter).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_keep_their_emitters_and_particles() {
        let logic = serde_json::json!({"particleSystems": [
            {"size": 64, "canvasId": 5, "offsetY": 12, "blend": 0.35, "bgColor": "ffffff", "emitters": [{"id": 1, "spriteId": 1, "maxNumParticles": 150, "particlesPerFrame": 30,
             "burstPulse": 2, "fuseTime": 1, "simulation": {"force": 300, "direction": -1, "gravity": 30, "airFriction": 0.2, "shape": "cone", "energy": 150},
             "particles": [{"lifeTime": 30, "fade": true, "frames": ["a", "b"]}]}]},
            {"size": 1}
        ]});
        let systems = particle_systems(Some(&logic));
        assert_eq!(systems.len(), 2);
        assert_eq!((systems[0].size, systems[0].canvas, systems[0].offset_y), (64, Some(5), 12.0));
        let emitter = &systems[0].emitters[0];
        assert_eq!((emitter.sprite, emitter.max_particles, emitter.burst_pulse, emitter.shape), (Some(1), 150, 2, EmissionShape::Cone));
        assert_eq!(emitter.particles, vec![ParticleKind { life_time: 30.0, fades: true, frames: vec!["a".into(), "b".into()] }]);
        assert_eq!((systems[0].blend, systems[0].background), (0.35, 0xFF_FF_FF));
        assert_eq!((systems[1].blend, systems[1].background), (DEFAULT_BLEND, BLACK));
        assert_eq!((systems[1].canvas, systems[1].offset_y, systems[1].emitters.len()), (None, DEFAULT_OFFSET_Y, 0));
        assert!(particle_systems(None).is_empty());
    }
}
