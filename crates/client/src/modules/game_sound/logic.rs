use ahash::AHashMap;
use assets::furni::FurniModel;

use super::status::Cue;

const HIGHEST_SEMITONE: i32 = 12;
const LOWEST_SEMITONE: i32 = -12;
const UNINITIALIZED: i32 = -1;
const CUCKOO_PITCH_BASE: f64 = 1.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoomSound {
    SampleInitialized { object: i32, sample: i32, pitch: f64 },
    SampleDisposed { object: i32 },
    PlaySample { object: i32 },
    PlayAtPitch { cue: Cue, pitch: f64 },
    JukeboxInit { object: i32 },
    JukeboxStart,
    JukeboxStop,
    JukeboxDispose { object: i32 },
    MachineInit { object: i32 },
    MachineStart { object: i32 },
    MachineStop { object: i32 },
    MachineDispose { object: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Machine {
    Jukebox,
    SoundMachine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Logic {
    SoundBlock { sample: i32, no_pitch: bool, state: i32, last_z: f64 },
    CuckooClock { state: i32, last_z: Option<f64> },
    Machine { kind: Machine, initialized: bool, dispose_allowed: bool, current: i32 },
    Silent,
}

impl Logic {
    fn from_model(model: &FurniModel) -> Self {
        match &*model.logic_type {
            "furniture_soundblock" => {
                let (sample, no_pitch) = model.sound_sample.map_or((UNINITIALIZED, false), |s| (s.id, s.no_pitch));
                Self::SoundBlock { sample, no_pitch, state: UNINITIALIZED, last_z: 0.0 }
            }
            "furniture_cuckoo_clock" => Self::CuckooClock { state: UNINITIALIZED, last_z: None },
            "furniture_jukebox" => Self::Machine { kind: Machine::Jukebox, initialized: false, dispose_allowed: false, current: -1 },
            "furniture_sound_machine" => {
                Self::Machine { kind: Machine::SoundMachine, initialized: false, dispose_allowed: false, current: -1 }
            }
            _ => Self::Silent,
        }
    }
}

pub fn pitch_for_height(z: f64, no_pitch: bool) -> f64 {
    let mut semitone = (z * 2.0) as i32;
    if semitone > HIGHEST_SEMITONE {
        semitone = 0.min(LOWEST_SEMITONE + (semitone - HIGHEST_SEMITONE - 1));
    }
    if no_pitch { 1.0 } else { 2f64.powf(semitone as f64 / 12.0) }
}

struct Object {
    class: Box<str>,
    z: f64,
    state: i32,
    logic: Option<Logic>,
}

#[derive(Default)]
pub struct RoomLogic {
    objects: AHashMap<i32, Object>,
    pub out: Vec<RoomSound>,
}

impl RoomLogic {
    pub fn add(&mut self, id: i32, class: Box<str>, z: f64, state: i32) {
        self.remove(id);
        self.objects.insert(id, Object { class, z, state, logic: None });
    }

    pub fn moved(&mut self, id: i32, z: f64, state: i32) {
        let Some(o) = self.objects.get_mut(&id) else { return };
        o.z = z;
        o.state = state;
        if let Some(logic) = o.logic.as_mut() {
            location(id, logic, Some(z), &mut self.out);
            data(id, logic, z, state, &mut self.out);
        }
    }

    pub fn data_changed(&mut self, id: i32, state: i32) {
        let Some(o) = self.objects.get_mut(&id) else { return };
        o.state = state;
        if let Some(logic) = o.logic.as_mut() {
            location(id, logic, None, &mut self.out);
            data(id, logic, o.z, state, &mut self.out);
        }
    }

    pub fn remove(&mut self, id: i32) {
        if let Some(o) = self.objects.remove(&id)
            && let Some(logic) = o.logic
        {
            dispose(id, &logic, &mut self.out);
        }
    }

    pub fn clear(&mut self) {
        let ids: Vec<i32> = self.objects.keys().copied().collect();
        for id in ids {
            self.remove(id);
        }
    }

    pub fn attach<'m>(&mut self, mut model: impl FnMut(&str) -> Option<&'m FurniModel>) {
        for (&id, o) in self.objects.iter_mut().filter(|(_, o)| o.logic.is_none()) {
            let Some(mut logic) = model(&o.class).map(Logic::from_model) else { continue };
            location(id, &mut logic, Some(o.z), &mut self.out);
            data(id, &mut logic, o.z, o.state, &mut self.out);
            o.logic = Some(logic);
        }
    }
}

fn location(id: i32, logic: &mut Logic, z: Option<f64>, out: &mut Vec<RoomSound>) {
    match logic {
        Logic::CuckooClock { last_z, .. } => {
            if let Some(z) = z {
                *last_z = Some(z);
            }
        }
        Logic::Machine { kind, initialized, dispose_allowed, .. } => {
            if !*initialized {
                *dispose_allowed = true;
                *initialized = true;
                out.push(match kind {
                    Machine::Jukebox => RoomSound::JukeboxInit { object: id },
                    Machine::SoundMachine => RoomSound::MachineInit { object: id },
                });
            }
        }
        Logic::SoundBlock { .. } | Logic::Silent => {}
    }
}

fn data(id: i32, logic: &mut Logic, z: f64, new_state: i32, out: &mut Vec<RoomSound>) {
    match logic {
        Logic::SoundBlock { sample, no_pitch, state, last_z } => {
            if *state == UNINITIALIZED {
                *last_z = z;
                out.push(RoomSound::SampleInitialized { object: id, sample: *sample, pitch: pitch_for_height(z, *no_pitch) });
            }
            if *state != UNINITIALIZED && *last_z != z {
                *last_z = z;
            }
            if *state != UNINITIALIZED && new_state != *state {
                out.push(RoomSound::PlaySample { object: id });
            }
            *state = new_state;
        }
        Logic::CuckooClock { state, last_z } => {
            if *state != UNINITIALIZED && new_state != *state {
                out.push(RoomSound::PlayAtPitch { cue: Cue::CuckooClock, pitch: 2f64.powf(last_z.unwrap_or(0.0) - CUCKOO_PITCH_BASE) });
            }
            *state = new_state;
        }
        Logic::Machine { kind, initialized, current, .. } => {
            if !*initialized {
                return;
            }
            if new_state != *current {
                *current = new_state;
                let sound = match (kind, new_state) {
                    (Machine::Jukebox, 1) => RoomSound::JukeboxStart,
                    (Machine::Jukebox, 0) => RoomSound::JukeboxStop,
                    (Machine::SoundMachine, 1) => RoomSound::MachineStart { object: id },
                    (Machine::SoundMachine, 0) => RoomSound::MachineStop { object: id },
                    _ => return,
                };
                out.push(sound);
            }
        }
        Logic::Silent => {}
    }
}

fn dispose(id: i32, logic: &Logic, out: &mut Vec<RoomSound>) {
    match logic {
        Logic::SoundBlock { state, .. } if *state != UNINITIALIZED => out.push(RoomSound::SampleDisposed { object: id }),
        Logic::Machine { kind, dispose_allowed: true, .. } => out.push(match kind {
            Machine::Jukebox => RoomSound::JukeboxDispose { object: id },
            Machine::SoundMachine => RoomSound::MachineDispose { object: id },
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use assets::furni::{SoundSample, Visualization};

    use super::*;

    fn model(logic: &str, sample: Option<i32>) -> FurniModel {
        FurniModel {
            logic_type: logic.into(),
            visualization: Visualization::Animated,
            dimensions: [1.0; 3],
            directions: Vec::new(),
            sizes: Vec::new(),
            sound_sample: sample.map(|id| SoundSample { id, no_pitch: false }),
            credits: None,
            action: None,
            particle_systems: Vec::new(),
        }
    }

    #[test]
    fn pitch_rises_by_semitones_per_half_tile_and_wraps() {
        assert_eq!(pitch_for_height(0.0, false), 1.0);
        assert!((pitch_for_height(6.0, false) - 2.0).abs() < 1e-12);
        assert!((pitch_for_height(0.5, false) - 2f64.powf(1.0 / 12.0)).abs() < 1e-12);
        assert!((pitch_for_height(6.5, false) - 0.5).abs() < 1e-12);
        assert!((pitch_for_height(9.0, false) - 2f64.powf(-7.0 / 12.0)).abs() < 1e-12);
        assert_eq!(pitch_for_height(12.5, false), 1.0);
        assert_eq!(pitch_for_height(3.0, true), 1.0);
    }

    #[test]
    fn soundblock_initializes_once_then_plays_on_state_changes() {
        let mut logic = RoomLogic::default();
        logic.add(7, "sound_block".into(), 1.0, 0);
        let block = model("furniture_soundblock", Some(44));
        logic.attach(|_| Some(&block));
        assert_eq!(logic.out, vec![RoomSound::SampleInitialized { object: 7, sample: 44, pitch: pitch_for_height(1.0, false) }]);
        logic.out.clear();
        logic.data_changed(7, 0);
        assert!(logic.out.is_empty());
        logic.data_changed(7, 1);
        logic.data_changed(7, 2);
        assert_eq!(logic.out, vec![RoomSound::PlaySample { object: 7 }, RoomSound::PlaySample { object: 7 }]);
        logic.out.clear();
        logic.remove(7);
        assert_eq!(logic.out, vec![RoomSound::SampleDisposed { object: 7 }]);
    }

    #[test]
    fn jukebox_inits_on_first_update_and_follows_its_state() {
        let mut logic = RoomLogic::default();
        logic.add(3, "jukebox".into(), 0.0, 1);
        let jukebox = model("furniture_jukebox", None);
        logic.attach(|_| Some(&jukebox));
        logic.data_changed(3, 1);
        logic.data_changed(3, 0);
        logic.clear();
        let (init, dispose) = (RoomSound::JukeboxInit { object: 3 }, RoomSound::JukeboxDispose { object: 3 });
        assert_eq!(logic.out, vec![init, RoomSound::JukeboxStart, RoomSound::JukeboxStop, dispose]);
    }

    #[test]
    fn cuckoo_clock_chimes_at_a_height_pitch_after_the_first_state() {
        let mut logic = RoomLogic::default();
        logic.add(4, "clock".into(), 1.2, 0);
        let clock = model("furniture_cuckoo_clock", None);
        logic.attach(|_| Some(&clock));
        assert!(logic.out.is_empty());
        logic.data_changed(4, 1);
        assert_eq!(logic.out, vec![RoomSound::PlayAtPitch { cue: Cue::CuckooClock, pitch: 1.0 }]);
    }

    #[test]
    fn other_logic_types_are_silent() {
        let mut logic = RoomLogic::default();
        logic.add(1, "chair".into(), 0.0, 0);
        let chair = model("furniture_basic", None);
        logic.attach(|_| Some(&chair));
        logic.data_changed(1, 1);
        logic.clear();
        assert!(logic.out.is_empty());
    }
}
