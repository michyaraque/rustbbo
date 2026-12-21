use std::sync::Arc;

use ahash::AHashSet;
use assets::cache::{ByteLru, Weigh};
use sound::decode::Pcm;
use sound::output::{Output, Source, VoiceId};
use sound::trax::packs;

use super::loader::{Job, Loader};

const SAME_SAMPLE_MS: f64 = 30.0;
const MAX_PLAYING: usize = 6;
const CACHE_BYTES: usize = 16 << 20;
pub const ANY_ROOM: i32 = -1;

struct Clip(Arc<Pcm>);

impl Weigh for Clip {
    fn weight(&self) -> usize {
        self.0.heap_bytes()
    }
}

struct SampleSound {
    sample: i32,
    room: i32,
    voice: Option<VoiceId>,
    started_ms: f64,
    finished: bool,
    preview: bool,
}

impl SampleSound {
    fn ready(&self) -> bool {
        self.voice.is_some()
    }

    fn stop(&mut self, audio: &mut Output) {
        if let Some(voice) = self.voice.take() {
            audio.stop(voice);
        }
        self.finished = true;
    }
}

pub struct TraxSamples {
    cache: ByteLru<i32, Clip>,
    loading: AHashSet<i32>,
    sounds: Vec<SampleSound>,
    volume: f32,
}

impl Default for TraxSamples {
    fn default() -> Self {
        Self { cache: ByteLru::new(CACHE_BYTES), loading: AHashSet::new(), sounds: Vec::new(), volume: 1.0 }
    }
}

pub struct Play {
    pub sample: i32,
    pub room: i32,
    pub active_room: i32,
    pub now_ms: f64,
    pub preview: bool,
}

impl TraxSamples {
    fn can_play(&self, sample: i32, now_ms: f64) -> bool {
        let mut playing = 0;
        for s in self.sounds.iter().filter(|s| s.ready() && !s.finished) {
            if s.sample == sample && now_ms - s.started_ms <= SAME_SAMPLE_MS {
                return false;
            }
            playing += 1;
            if playing >= MAX_PLAYING {
                return false;
            }
        }
        true
    }

    fn start(&mut self, index: usize, now_ms: f64, audio: &mut Output) {
        let (sample, volume) = (self.sounds[index].sample, self.volume);
        let Some(pcm) = self.cache.get(&sample).map(|c| c.0.clone()) else { return };
        let sound = &mut self.sounds[index];
        sound.voice = Some(audio.play(Source::Clip { pcm, offset: 0.0, loops: 0 }, volume));
        sound.started_ms = now_ms;
    }

    pub fn play(&mut self, play: Play, url: impl FnOnce(i32) -> Option<String>, loader: &mut Loader, audio: &mut Output) -> bool {
        let Play { sample, room, active_room, now_ms, preview } = play;
        if preview {
            self.stop_preview(audio);
        }
        if !packs::is_sample(sample) || (room != ANY_ROOM && room != active_room) || !self.can_play(sample, now_ms) {
            return false;
        }
        self.sounds.push(SampleSound { sample, room, voice: None, started_ms: 0.0, finished: false, preview });
        let index = self.sounds.len() - 1;
        if self.cache.contains(&sample) {
            self.start(index, now_ms, audio);
        } else if self.loading.insert(sample) {
            match url(sample) {
                Some(url) => {
                    loader.request(&Job::Sample(sample), &url);
                }
                None => {
                    self.loading.remove(&sample);
                    self.sounds[index].finished = true;
                }
            }
        }
        true
    }

    pub fn loaded(&mut self, sample: i32, pcm: Option<Arc<Pcm>>, active_room: i32, now_ms: f64, audio: &mut Output) {
        if !self.loading.remove(&sample) {
            return;
        }
        let ok = pcm.is_some();
        if let Some(pcm) = pcm {
            self.cache.insert(sample, Clip(pcm));
        }
        for i in 0..self.sounds.len() {
            let s = &self.sounds[i];
            if s.sample != sample || s.finished || s.ready() {
                continue;
            }
            if ok && (s.room == ANY_ROOM || s.room == active_room) && self.can_play(sample, now_ms) {
                self.start(i, now_ms, audio);
            } else {
                self.sounds[i].stop(audio);
            }
        }
    }

    pub fn stop_preview(&mut self, audio: &mut Output) {
        for s in self.sounds.iter_mut().filter(|s| s.preview) {
            s.stop(audio);
        }
    }

    pub fn voice_finished(&mut self, voice: VoiceId) {
        if let Some(s) = self.sounds.iter_mut().find(|s| s.voice == Some(voice)) {
            s.voice = None;
            s.finished = true;
        }
    }

    pub fn set_volume(&mut self, volume: f32, audio: &mut Output) {
        self.volume = volume;
        for s in &self.sounds {
            if let Some(voice) = s.voice {
                audio.set_volume(voice, volume);
            }
        }
    }

    pub fn update(&mut self, active_room: i32, audio: &mut Output) {
        for s in &mut self.sounds {
            if s.room != ANY_ROOM && s.room != active_room {
                s.stop(audio);
            }
        }
        self.sounds.retain(|s| !s.finished);
    }

    pub fn room_disposed(&mut self, audio: &mut Output) {
        for s in self.sounds.iter_mut().filter(|s| s.room != ANY_ROOM) {
            s.stop(audio);
        }
        self.sounds.retain(|s| !s.finished);
    }

    pub fn clear(&mut self, audio: &mut Output) {
        for s in &mut self.sounds {
            s.stop(audio);
        }
        self.sounds.clear();
        self.loading.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: i32 = 7;

    struct Fixture {
        samples: TraxSamples,
        audio: Output,
        loader: Loader,
    }

    impl Fixture {
        fn with(ids: &[i32]) -> Self {
            let mut samples = TraxSamples::default();
            for &id in ids {
                samples.cache.insert(id, Clip(Arc::new(Pcm::mono(vec![0.5; 64]))));
            }
            Self { samples, audio: Output::headless(), loader: Loader::new(assets::fetch::Http::new(None)) }
        }

        fn play(&mut self, sample: i32, room: i32, now_ms: f64, preview: bool) -> bool {
            let play = Play { sample, room, active_room: ROOM, now_ms, preview };
            self.samples.play(play, |_| None, &mut self.loader, &mut self.audio)
        }

        fn playing(&self) -> Vec<i32> {
            self.samples.sounds.iter().filter(|s| s.ready() && !s.finished).map(|s| s.sample).collect()
        }
    }

    #[test]
    fn samples_only_play_in_their_room_and_need_a_known_id() {
        let mut f = Fixture::with(&[1, 700]);
        assert!(!f.play(1, ROOM + 1, 0.0, false));
        assert!(!f.play(700, ROOM, 0.0, false));
        assert!(f.play(1, ROOM, 0.0, false));
        assert_eq!(f.playing(), vec![1]);
        f.samples.update(ROOM + 1, &mut f.audio);
        assert!(f.samples.sounds.is_empty());
    }

    #[test]
    fn repeats_wait_thirty_milliseconds_and_six_sounds_fill_the_mix() {
        let mut f = Fixture::with(&[1, 2, 3, 4, 5, 6, 7]);
        assert!(f.play(1, ROOM, 100.0, false));
        assert!(!f.play(1, ROOM, 130.0, false));
        assert!(f.play(1, ROOM, 131.0, false));
        for id in 2..=5 {
            assert!(f.play(id, ROOM, 131.0, false));
        }
        assert!(!f.play(6, ROOM, 500.0, false));
        let voice = f.samples.sounds[0].voice.unwrap();
        f.samples.voice_finished(voice);
        assert!(f.play(6, ROOM, 500.0, false));
    }

    #[test]
    fn a_preview_replaces_the_previous_one_and_survives_leaving_the_room() {
        let mut f = Fixture::with(&[1, 2]);
        assert!(f.play(1, ANY_ROOM, 0.0, true));
        assert!(f.play(1, ANY_ROOM, 1.0, true));
        assert!(f.play(2, ROOM, 1.0, false));
        assert_eq!(f.playing(), vec![1, 2]);
        f.samples.room_disposed(&mut f.audio);
        assert_eq!(f.playing(), vec![1]);
        f.samples.stop_preview(&mut f.audio);
        assert!(f.playing().is_empty());
    }

    #[test]
    fn sounds_waiting_for_their_sample_start_when_it_arrives() {
        let mut f = Fixture::with(&[]);
        f.samples.loading.insert(3);
        assert!(f.play(3, ROOM, 0.0, false));
        assert!(f.playing().is_empty());
        f.samples.loaded(3, Some(Arc::new(Pcm::mono(vec![0.5; 64]))), ROOM, 40.0, &mut f.audio);
        assert_eq!(f.playing(), vec![3]);
        f.samples.loading.insert(4);
        assert!(f.play(4, ROOM, 50.0, false));
        f.samples.loaded(4, None, ROOM, 60.0, &mut f.audio);
        f.samples.update(ROOM, &mut f.audio);
        assert_eq!(f.samples.sounds.len(), 1);
    }
}
