use std::sync::Arc;

use ahash::AHashMap;
use assets::cache::{ByteLru, Weigh};
use sound::decode::Pcm;
use sound::output::{Output, Source, VoiceId};
use sound::pitch::pitched;

use super::loader::{Job, Loader};
use super::status::Cue;

pub const BUNDLE: &str = "sound-manager-flash10-com";
const REPLAY_GUARD_MS: f64 = 200.0;
const CACHE_BYTES: usize = 8 << 20;

#[derive(Clone)]
struct Clip(Arc<Pcm>);

impl Weigh for Clip {
    fn weight(&self) -> usize {
        self.0.heap_bytes()
    }
}

struct Sound {
    loops: u32,
    voice: Option<VoiceId>,
}

#[derive(Clone, Copy)]
enum Pending {
    Play(Cue),
    Pitch(Cue, f64),
}

pub struct Generic {
    base: String,
    files: Option<AHashMap<Box<str>, Box<str>>>,
    cache: ByteLru<&'static str, Clip>,
    pending: Vec<Pending>,
    sounds: AHashMap<Cue, Sound>,
    last_play: AHashMap<Cue, f64>,
}

impl Default for Generic {
    fn default() -> Self {
        Self {
            base: String::new(),
            files: None,
            cache: ByteLru::new(CACHE_BYTES),
            pending: Vec::new(),
            sounds: AHashMap::new(),
            last_play: AHashMap::new(),
        }
    }
}

impl Generic {
    pub fn index_url(&mut self, client_assets: &str) -> String {
        self.base = format!("{}/{BUNDLE}", client_assets.trim_end_matches('/'));
        format!("{}/bundle.json", self.base)
    }

    pub fn set_index(&mut self, files: AHashMap<Box<str>, Box<str>>) {
        self.files = Some(files);
    }

    fn exists(&self, cue: Cue) -> bool {
        self.files.as_ref().is_some_and(|f| f.contains_key(cue.asset()))
    }

    fn clip(&mut self, cue: Cue, loader: &mut Loader) -> Option<Arc<Pcm>> {
        if let Some(Clip(pcm)) = self.cache.get(&cue.asset()) {
            return Some(pcm.clone());
        }
        let file = self.files.as_ref()?.get(cue.asset())?;
        let url = format!("{}/{file}", self.base);
        loader.request(&Job::Generic(cue.asset().to_string()), &url);
        None
    }

    pub fn play(&mut self, cue: Cue, loops: u32, now: f64, volume: f32, loader: &mut Loader, audio: &mut Output) {
        if self.last_play.get(&cue).is_some_and(|&last| now - last <= REPLAY_GUARD_MS) {
            return;
        }
        if !self.sounds.contains_key(&cue) {
            if !self.exists(cue) {
                return;
            }
            self.sounds.insert(cue, Sound { loops, voice: None });
        }
        if let Some(voice) = self.sounds.get(&cue).and_then(|s| s.voice) {
            audio.set_volume(voice, volume);
        }
        self.last_play.insert(cue, now);
        match self.clip(cue, loader) {
            Some(pcm) => self.start(cue, pcm, volume, audio),
            None => self.pending.push(Pending::Play(cue)),
        }
    }

    fn start(&mut self, cue: Cue, pcm: Arc<Pcm>, volume: f32, audio: &mut Output) {
        if let Some(sound) = self.sounds.get_mut(&cue) {
            sound.voice = Some(audio.play(Source::Clip { pcm, offset: 0.0, loops: sound.loops }, volume));
        }
    }

    pub fn play_at_pitch(&mut self, cue: Cue, pitch: f64, loader: &mut Loader, audio: &mut Output) {
        if !self.exists(cue) {
            return;
        }
        match self.clip(cue, loader) {
            Some(pcm) => Self::start_pitched(&pcm, pitch, audio),
            None => self.pending.push(Pending::Pitch(cue, pitch)),
        }
    }

    fn start_pitched(pcm: &Pcm, pitch: f64, audio: &mut Output) {
        let left: Vec<f32> = pcm.channel(0).collect();
        let buffer = Arc::new(Pcm::mono(pitched(&left, pitch)));
        audio.play(Source::Clip { pcm: buffer, offset: 0.0, loops: 0 }, 0.0);
    }

    pub fn stop(&mut self, cue: Cue, audio: &mut Output) {
        if let Some(voice) = self.sounds.get(&cue).and_then(|s| s.voice) {
            audio.stop(voice);
        }
    }

    pub fn loaded(&mut self, name: &str, pcm: Option<Arc<Pcm>>, volume: f32, audio: &mut Output) {
        let pending = std::mem::take(&mut self.pending);
        let (ready, waiting): (Vec<Pending>, Vec<Pending>) = pending.into_iter().partition(|p| match p {
            Pending::Play(c) | Pending::Pitch(c, _) => c.asset() == name,
        });
        self.pending = waiting;
        let Some(pcm) = pcm else { return };
        let Some(asset) = ready.first().map(|p| match p {
            Pending::Play(c) | Pending::Pitch(c, _) => c.asset(),
        }) else {
            return;
        };
        self.cache.insert(asset, Clip(pcm.clone()));
        for p in ready {
            match p {
                Pending::Play(cue) => self.start(cue, pcm.clone(), volume, audio),
                Pending::Pitch(_, pitch) => Self::start_pitched(&pcm, pitch, audio),
            }
        }
    }
}
