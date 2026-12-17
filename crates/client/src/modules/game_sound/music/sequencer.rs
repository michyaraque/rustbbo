use sound::output::{Output, Source, VoiceId};
use sound::trax::{Range, SAMPLES_PER_SECOND, Sequence, TraxData, TraxMixer};

use super::samples::TraxSamples;

const RATE: f64 = SAMPLES_PER_SECOND as f64;

pub struct Sequencer {
    pub song_id: i32,
    pub data: TraxData,
    pub ready: bool,
    sequence: Option<Sequence>,
    volume: f32,
    position: i64,
    length: i64,
    fade_in: i64,
    fade_out: i64,
    finished: bool,
    voice: Option<VoiceId>,
}

impl Sequencer {
    pub fn new(song_id: i32, data: TraxData, volume: f32) -> Self {
        Self {
            song_id,
            data,
            ready: true,
            sequence: None,
            volume,
            position: 0,
            length: 0,
            fade_in: 0,
            fade_out: 0,
            finished: true,
            voice: None,
        }
    }

    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }

    pub fn set_position(&mut self, seconds: f64) {
        self.position = ((seconds * RATE).floor() as i64).max(0);
    }

    pub fn set_fade_in(&mut self, seconds: f64) {
        self.fade_in = (seconds * RATE).floor() as i64;
    }

    pub fn set_fade_out(&mut self, seconds: f64) {
        self.fade_out = (seconds * RATE).floor() as i64;
    }

    pub fn set_volume(&mut self, volume: f32, audio: &mut Output) {
        self.volume = volume;
        if let Some(voice) = self.voice {
            audio.set_volume(voice, volume);
        }
    }

    fn prepare(&mut self, samples: &mut TraxSamples, now: f64) -> bool {
        if !self.ready {
            return false;
        }
        if self.sequence.is_some() {
            return true;
        }
        let song = self.song_id;
        let Some(sequence) = Sequence::prepare(&self.data, |id| samples.use_sample(id, song, now)) else {
            return false;
        };
        self.length = sequence.length;
        self.sequence = Some(sequence);
        true
    }

    pub fn play(&mut self, play_length: f64, samples: &mut TraxSamples, now: f64, audio: &mut Output) -> bool {
        if !self.prepare(samples, now) {
            return false;
        }
        if self.voice.is_some() {
            self.stop_immediately(audio);
        }
        self.finished = false;
        let play_length = (play_length * RATE).floor() as i64;
        let end = if play_length > 0 { self.length.min(self.position + play_length) } else { self.length };
        let range = Range { start: self.position, end, fade_in: self.fade_in, fade_out: self.fade_out };
        let sequence = self.sequence.clone().unwrap_or_default();
        self.voice = Some(audio.play(Source::Trax(TraxMixer::new(sequence, range)), self.volume));
        true
    }

    #[must_use]
    pub fn stop(&mut self, audio: &mut Output) -> bool {
        if self.fade_out > 0 && !self.finished {
            if let Some(voice) = self.voice {
                audio.fade_out(voice, self.fade_out as f64 / RATE);
            }
            false
        } else {
            self.finished = true;
            self.stop_immediately(audio);
            true
        }
    }

    pub fn stop_immediately(&mut self, audio: &mut Output) {
        if let Some(voice) = self.voice.take() {
            audio.stop(voice);
        }
    }

    #[must_use]
    pub fn voice_finished(&mut self) -> bool {
        self.voice = None;
        if self.finished {
            return false;
        }
        self.finished = true;
        true
    }
}
