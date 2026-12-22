use assets::furni::{EmissionShape, Emitter, FurniModel, ParticleSystem};
use assets::library::{AssetFrame, Library};
use glam::DVec3;

use super::Layer;
use crate::animation::Dice;

const TIME_STEP: f64 = 0.1;
const FULL_SIZE: f64 = 64.0;
const FLOOR_Y: f64 = 10.0;
const MIN_LIFE: f64 = 10.0;
const DEFAULT_LIFE: f64 = 20.0;
const DEPTH_STEP: f64 = 1e-7;
const OPAQUE: u32 = 0xFF;
const FADED: f64 = 0.5 / 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Body {
    at: DVec3,
    last: DVec3,
}

impl Body {
    fn launched(at: DVec3, velocity: DVec3) -> Self {
        Self { at, last: at - velocity * TIME_STEP }
    }

    fn step(&mut self, emitter: &Emitter) {
        let friction = emitter.air_friction;
        let fall = DVec3::new(0.0, emitter.gravity * TIME_STEP * TIME_STEP, 0.0);
        let next = self.at * (2.0 - friction) - self.last * (1.0 - friction) + fall;
        self.last = std::mem::replace(&mut self.at, next);
    }

    fn scale(&mut self, ratio: f64) {
        self.at *= ratio;
        self.last *= ratio;
    }
}

#[derive(Debug, Clone, Copy)]
struct Particle {
    body: Body,
    kind: usize,
    age: i32,
    life_time: i32,
    fade_start: f64,
}

impl Particle {
    fn alpha(&self, fades: bool) -> f64 {
        let (age, life) = (f64::from(self.age), f64::from(self.life_time));
        if fades && age / life > self.fade_start { ((life - age) / (life * (1.0 - self.fade_start))).clamp(0.0, 1.0) } else { 1.0 }
    }
}

#[derive(Debug, Clone)]
struct Emission {
    emitter: usize,
    body: Body,
    age: i32,
    emitted: usize,
    burning: bool,
    exploded: bool,
    particles: Vec<Particle>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spark {
    pub frame: Option<AssetFrame>,
    pub x: i32,
    pub y: i32,
    pub alpha: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SparkCanvas {
    pub size: (u16, u16),
    pub background: u32,
    pub kept: f32,
    pub sparks: Vec<Spark>,
    pub serial: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Particles {
    system: Option<usize>,
    emission: Option<Emission>,
    ready: bool,
    canvas: SparkCanvas,
    composed: bool,
    fresh: bool,
    fading: u32,
}

fn trail_length(blend: f64) -> u32 {
    if blend >= 1.0 { 1 } else { (FADED.ln() / (1.0 - blend).ln()).ceil().max(1.0) as u32 }
}

fn random_sign(dice: &mut impl Dice) -> f64 {
    let positive = dice.unit() < 0.5;
    let value = dice.unit();
    if positive { value } else { -value }
}

fn direction(shape: EmissionShape, dice: &mut impl Dice) -> DVec3 {
    let x = random_sign(dice);
    let y = match shape {
        EmissionShape::Cone => -(dice.unit() + 1.0),
        EmissionShape::Plane => 0.0,
        EmissionShape::Sphere => random_sign(dice),
    };
    DVec3::new(x, y, random_sign(dice)).normalize_or_zero()
}

impl Emission {
    fn new(index: usize, emitter: &Emitter) -> Self {
        let velocity = DVec3::new(0.0, emitter.direction, 0.0).normalize_or_zero() * emitter.force;
        Self {
            emitter: index,
            body: Body::launched(DVec3::ZERO, velocity),
            age: 0,
            emitted: 0,
            burning: false,
            exploded: false,
            particles: Vec::with_capacity(emitter.max_particles),
        }
    }

    fn active(&self, emitter: &Emitter) -> bool {
        self.age <= emitter.fuse_time || self.emitted < emitter.max_particles || !self.particles.is_empty()
    }

    fn release(&mut self, emitter: &Emitter, dice: &mut impl Dice) {
        let kind = (dice.unit() * emitter.particles.len() as f64) as usize;
        let life_time = emitter.particles.get(kind).map_or(DEFAULT_LIFE, |kind| kind.life_time);
        for _ in 0..emitter.particles_per_frame {
            let velocity = direction(emitter.shape, dice) * emitter.energy;
            self.particles.push(Particle {
                body: Body::launched(self.body.at, velocity),
                kind,
                age: 0,
                life_time: (dice.unit() * life_time + MIN_LIFE) as i32,
                fade_start: 0.5 + dice.unit() * 0.5,
            });
            self.emitted += 1;
        }
    }

    fn step(&mut self, emitter: &Emitter, dice: &mut impl Dice) {
        self.exploded |= self.burning;
        self.age += 1;
        let more = self.emitted < emitter.max_particles;
        if self.age == emitter.fuse_time {
            self.burning = true;
            if more && self.age > 1 {
                self.release(emitter, dice);
            }
        }
        if self.age <= emitter.fuse_time || self.emitted < emitter.max_particles {
            self.body.step(emitter);
        }
        for particle in &mut self.particles {
            particle.age += 1;
            particle.body.step(emitter);
        }
        self.particles.retain(|particle| particle.body.at.y <= FLOOR_Y && particle.age <= particle.life_time);
        if self.age > emitter.fuse_time && self.emitted < emitter.max_particles && self.age % emitter.burst_pulse == 0 {
            self.release(emitter, dice);
        }
    }
}

impl Particles {
    fn current<'a>(&self, model: &'a FurniModel) -> Option<(&'a ParticleSystem, &'a Emitter, &Emission)> {
        let system = model.particle_systems.get(self.system?)?;
        let emission = self.emission.as_ref()?;
        Some((system, system.emitters.get(emission.emitter)?, emission))
    }

    pub fn set_composed(&mut self, composed: bool) {
        self.composed = composed;
    }

    pub fn canvas(&self) -> Option<&SparkCanvas> {
        (self.fading > 0).then_some(&self.canvas)
    }

    fn paints(&self, system: &ParticleSystem) -> bool {
        self.composed && system.background >> 24 == OPAQUE
    }

    pub fn start(&mut self, model: &FurniModel, animation: i32) {
        self.fading = 0;
        self.fresh = true;
        let Some(system) = self.system.and_then(|index| model.particle_systems.get(index)) else { return };
        let index = system.emitters.iter().position(|emitter| emitter.id == animation);
        self.emission = index.map(|index| Emission::new(index, &system.emitters[index]));
    }

    pub fn select(&mut self, model: &FurniModel, scale: i32) {
        let system = model.particle_systems.iter().position(|system| system.size == scale);
        if !self.ready {
            self.ready = true;
            self.system = system;
            return;
        }
        if system == self.system {
            return;
        }
        self.fading = 0;
        self.fresh = true;
        let previous = self.current(model).map(|(system, emitter, emission)| (system.size, emitter.id, emission.clone()));
        self.system = system;
        self.emission = None;
        let Some((size, id, previous)) = previous else { return };
        self.start(model, id);
        if let Some(emission) = self.emission.as_mut() {
            emission.body = previous.body;
            emission.body.scale(f64::from(size) / f64::from(scale));
            emission.age = previous.age;
            emission.burning = previous.burning;
        }
    }

    pub fn step(&mut self, model: &FurniModel, dice: &mut impl Dice) -> bool {
        let Some((system, emitter, emission)) = self.current(model) else { return false };
        let (active, paints) = (emission.active(emitter), self.paints(system));
        if !active {
            let fading = self.fading > 0;
            self.fading = self.fading.saturating_sub(1);
            return fading;
        }
        if let Some(emission) = self.emission.as_mut() {
            emission.step(emitter, dice);
            if paints && emission.exploded {
                self.fading = trail_length(system.blend);
            }
        }
        true
    }

    pub fn sprite_offset(&self, model: &FurniModel, layer: usize) -> Option<f64> {
        let (system, emitter, emission) = self.current(model)?;
        (emitter.sprite == Some(layer)).then(|| emission.body.at.y * f64::from(system.size) / FULL_SIZE)
    }

    pub fn hides(&self, model: &FurniModel, layer: usize) -> bool {
        self.current(model).is_some_and(|(system, emitter, emission)| {
            (emission.exploded && emitter.sprite == Some(layer)) || (system.canvas == Some(layer) && self.paints(system))
        })
    }

    fn paint(&mut self, model: &FurniModel, library: &Library, area: &Layer) -> Option<Layer> {
        let mut canvas = std::mem::take(&mut self.canvas);
        canvas.sparks.clear();
        let shown = self.current(model).filter(|_| self.fading > 0).map(|(system, emitter, emission)| {
            canvas.size = (area.frame.w, area.frame.h);
            canvas.background = system.background;
            canvas.kept = if self.fresh { 0.0 } else { (1.0 - system.blend) as f32 };
            canvas.serial += 1;
            let scale = f64::from(system.size) / FULL_SIZE;
            canvas.sparks.extend(emission.particles.iter().map(|particle| {
                let kind = emitter.particles.get(particle.kind);
                let frame = kind.and_then(|kind| kind.frames.get(particle.age as usize % kind.frames.len().max(1)));
                let frame = frame.and_then(|name| library.asset(name)).copied();
                let DVec3 { x, y, z } = particle.body.at;
                let (dx, dy) = frame.map_or((-1, -1), |frame| frame.draw_offset());
                Spark {
                    frame,
                    x: (f64::from(dx - area.x) + (x - z) * scale) as i32,
                    y: (f64::from(dy - area.y) - system.offset_y * scale + (y + (x + z) / 2.0) * scale) as i32,
                    alpha: (particle.alpha(kind.is_some_and(|kind| kind.fades)) * 255.0).round() as u8,
                }
            }));
            let frame = AssetFrame { w: area.frame.w, h: area.frame.h, ..AssetFrame::default() };
            Layer { frame, external: true, ..*area }
        });
        self.canvas = canvas;
        self.fresh &= shown.is_none();
        shown
    }

    pub fn draw(&mut self, model: &FurniModel, library: &Library, slots: &[Option<Layer>], out: &mut Vec<Layer>) {
        let Some((system, emitter, emission)) = self.current(model).filter(|(_, _, emission)| emission.exploded) else { return };
        let Some(canvas) = system.canvas.and_then(|canvas| slots.get(canvas)?.as_ref()) else { return };
        if self.paints(system) {
            if canvas.frame.w > 1 && canvas.frame.h > 1 {
                out.extend(self.paint(model, library, canvas));
            }
            return;
        }
        let scale = f64::from(system.size) / FULL_SIZE;
        for (order, particle) in emission.particles.iter().enumerate() {
            let Some(kind) = emitter.particles.get(particle.kind).filter(|kind| !kind.frames.is_empty()) else { continue };
            let Some(&frame) = library.asset(&kind.frames[particle.age as usize % kind.frames.len()]) else { continue };
            let DVec3 { x, y, z } = particle.body.at;
            let (dx, dy) = frame.draw_offset();
            out.push(Layer {
                frame,
                x: ((x - z) * scale).floor() as i32 + dx,
                y: ((y + (x + z) / 2.0 - system.offset_y) * scale).floor() as i32 + dy,
                relative_depth: canvas.relative_depth - order as f64 * DEPTH_STEP,
                alpha: (f64::from(canvas.alpha) * particle.alpha(kind.fades)).round() as u8,
                ..*canvas
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use assets::furni::{ParticleKind, Visualization};

    use super::*;

    struct Half;

    impl Dice for Half {
        fn unit(&mut self) -> f64 {
            0.5
        }
    }

    fn model() -> FurniModel {
        let emitter = Emitter {
            id: 1,
            sprite: Some(1),
            max_particles: 60,
            particles_per_frame: 30,
            burst_pulse: 2,
            fuse_time: 1,
            force: 300.0,
            direction: -1.0,
            gravity: 30.0,
            air_friction: 0.2,
            energy: 150.0,
            shape: EmissionShape::Sphere,
            particles: vec![ParticleKind { life_time: 30.0, fades: false, frames: vec!["spark".into()] }],
        };
        let system = |size| ParticleSystem { size, canvas: Some(5), offset_y: 10.0, blend: 1.0, background: 0xFF_FF_FF, emitters: vec![emitter.clone()] };
        FurniModel {
            logic_type: "furniture_present".into(),
            visualization: Visualization::GiftWrappedFireworks,
            dimensions: [1.0; 3],
            center_z: 0.5,
            directions: vec![0],
            sizes: Vec::new(),
            sound_sample: None,
            credits: None,
            action: None,
            particle_systems: vec![system(64), system(32)],
            planets: Vec::new(),
            plane_mask: None,
            custom_variables: Vec::new(),
        }
    }

    #[test]
    fn the_box_jumps_bursts_twice_and_settles() {
        let (model, mut particles) = (model(), Particles::default());
        particles.start(&model, 1);
        assert!(!particles.step(&model, &mut Half));
        particles.select(&model, 64);
        particles.start(&model, 1);
        assert!(particles.step(&model, &mut Half));
        assert!((particles.sprite_offset(&model, 1).unwrap() + 23.7).abs() < 1e-9);
        assert!(!particles.hides(&model, 1));
        particles.step(&model, &mut Half);
        assert!(particles.hides(&model, 1) && !particles.hides(&model, 0));
        assert_eq!(particles.emission.as_ref().unwrap().particles.len(), 30);
        particles.step(&model, &mut Half);
        particles.step(&model, &mut Half);
        assert_eq!(particles.emission.as_ref().unwrap().emitted, 60);
        let steps = (0..200).take_while(|_| particles.step(&model, &mut Half)).count();
        assert!(steps < 60, "{steps} steps");
        assert!(particles.emission.as_ref().unwrap().particles.is_empty());
    }

    #[test]
    fn other_animations_have_no_emitter_and_zooming_keeps_the_flight() {
        let (model, mut particles) = (model(), Particles::default());
        particles.select(&model, 64);
        particles.start(&model, 0);
        assert!(!particles.step(&model, &mut Half));
        particles.start(&model, 1);
        particles.step(&model, &mut Half);
        let before = particles.emission.as_ref().unwrap().body.at.y;
        particles.select(&model, 32);
        assert_eq!(particles.emission.as_ref().unwrap().body.at.y, before * 2.0);
        assert!(particles.step(&model, &mut Half) && particles.hides(&model, 1));
    }
}
