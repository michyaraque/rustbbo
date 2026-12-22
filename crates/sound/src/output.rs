use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::SAMPLE_RATE;
use crate::decode::Pcm;
use crate::trax::{BUFFER_LENGTH, TraxMixer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VoiceId(u64);

pub enum Source {
    Clip { pcm: Arc<Pcm>, offset: f64, loops: u32 },
    Trax(TraxMixer),
}

struct Clip {
    pcm: Arc<Pcm>,
    frame: usize,
    loops: u32,
}

struct Trax {
    mixer: TraxMixer,
    block: Vec<f32>,
    len: usize,
    index: usize,
    consumed: i64,
}

enum Kind {
    Clip(Clip),
    Trax(Box<Trax>),
}

impl Kind {
    fn pull(&mut self) -> Option<[f32; 2]> {
        match self {
            Kind::Clip(c) => {
                if c.frame >= c.pcm.frames() {
                    if c.loops == 0 {
                        return None;
                    }
                    c.loops -= 1;
                    c.frame = 0;
                }
                let channels = c.pcm.channels.max(1);
                let base = c.frame * channels;
                c.frame += 1;
                let left = c.pcm.data.get(base).copied().unwrap_or(0.0);
                let right = if channels > 1 { c.pcm.data.get(base + 1).copied().unwrap_or(0.0) } else { left };
                Some([left, right])
            }
            Kind::Trax(t) => {
                if t.index == t.len {
                    t.len = t.mixer.read(&mut t.block, true);
                    t.index = 0;
                    if t.len == 0 {
                        return None;
                    }
                }
                let v = t.block[t.index];
                t.index += 1;
                Some([v, v])
            }
        }
    }

    fn skip(&mut self, frames: i64) -> bool {
        match self {
            Kind::Clip(c) => {
                let total = c.pcm.frames();
                let mut left = frames.max(0) as usize;
                loop {
                    let room = total.saturating_sub(c.frame);
                    if left < room {
                        c.frame += left;
                        return true;
                    }
                    left -= room;
                    if c.loops == 0 || total == 0 {
                        c.frame = total;
                        return false;
                    }
                    c.loops -= 1;
                    c.frame = 0;
                }
            }
            Kind::Trax(t) => {
                t.consumed += frames;
                t.consumed < t.mixer.frames()
            }
        }
    }
}

struct Fade {
    total: f64,
    left: f64,
}

struct Voice {
    id: VoiceId,
    kind: Kind,
    volume: f32,
    fade: Option<Fade>,
    phase: f64,
    prev: [f32; 2],
    next: Option<[f32; 2]>,
    primed: bool,
    ended: bool,
}

impl Voice {
    fn frame(&mut self, step: f64) -> Option<[f32; 2]> {
        if !self.primed {
            self.primed = true;
            match self.kind.pull() {
                Some(first) => self.prev = first,
                None => self.ended = true,
            }
            self.next = self.kind.pull();
        }
        if self.ended || self.fade.as_ref().is_some_and(|f| f.left <= 0.0) {
            return None;
        }
        let fade = self.fade.as_mut().map_or(1.0, |f| {
            let gain = (f.left / f.total.max(1.0)).clamp(0.0, 1.0) as f32;
            f.left -= 1.0;
            gain
        });
        let gain = self.volume.max(0.0) * fade;
        let next = self.next.unwrap_or([0.0; 2]);
        let t = self.phase as f32;
        let out = [(self.prev[0] + (next[0] - self.prev[0]) * t) * gain, (self.prev[1] + (next[1] - self.prev[1]) * t) * gain];
        self.phase += step;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            match self.next {
                Some(n) => {
                    self.prev = n;
                    self.next = self.kind.pull();
                }
                None => {
                    self.ended = true;
                    break;
                }
            }
        }
        Some(out)
    }
}

pub struct Mixer {
    voices: Vec<Voice>,
    finished: Vec<VoiceId>,
    rate: u32,
    gain: f32,
}

impl Mixer {
    fn new(rate: u32) -> Self {
        Self { voices: Vec::new(), finished: Vec::new(), rate, gain: 1.0 }
    }

    fn render(&mut self, out: &mut [f32], channels: usize) {
        out.fill(0.0);
        let channels = channels.max(1);
        let step = SAMPLE_RATE as f64 / self.rate.max(1) as f64;
        let Self { voices, finished, .. } = self;
        voices.retain_mut(|voice| {
            for frame in out.chunks_exact_mut(channels) {
                let Some([l, r]) = voice.frame(step) else {
                    finished.push(voice.id);
                    return false;
                };
                if channels == 1 {
                    frame[0] += (l + r) * 0.5;
                } else {
                    frame[0] += l;
                    frame[1] += r;
                }
            }
            true
        });
        for v in out.iter_mut() {
            *v = (*v * self.gain).clamp(-1.0, 1.0);
        }
    }

    fn advance(&mut self, seconds: f64) {
        let frames = (seconds * SAMPLE_RATE as f64) as i64;
        let out_frames = seconds * self.rate as f64;
        let Self { voices, finished, .. } = self;
        voices.retain_mut(|voice| {
            let mut alive = voice.kind.skip(frames);
            if let Some(f) = voice.fade.as_mut() {
                f.left -= out_frames;
                alive &= f.left > 0.0;
            }
            if !alive {
                finished.push(voice.id);
            }
            alive
        });
    }
}

struct Device {
    _stop: Sender<()>,
}

pub struct Output {
    mixer: Arc<Mutex<Mixer>>,
    device: Option<Device>,
    next: u64,
}

impl Output {
    pub fn headless() -> Self {
        Self { mixer: Arc::new(Mutex::new(Mixer::new(SAMPLE_RATE))), device: None, next: 0 }
    }

    pub fn open(device: Option<&str>) -> Self {
        let mut output = Self::headless();
        output.switch(device);
        output
    }

    pub fn switch(&mut self, device: Option<&str>) {
        self.device = None;
        match start_device(self.mixer.clone(), device.map(str::to_string)) {
            Ok((rate, stop)) => {
                self.lock().rate = rate;
                self.device = Some(Device { _stop: stop });
                log::info!("audio output at {rate} Hz");
            }
            Err(e) => {
                self.lock().rate = SAMPLE_RATE;
                log::warn!("no audio output, sound runs silent: {e}");
            }
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.lock().gain = gain;
    }

    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    fn lock(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn play(&mut self, source: Source, volume: f32) -> VoiceId {
        self.next += 1;
        let id = VoiceId(self.next);
        let kind = match source {
            Source::Clip { pcm, offset, loops } => {
                let frame = ((offset.max(0.0) * SAMPLE_RATE as f64) as usize).min(pcm.frames());
                Kind::Clip(Clip { pcm, frame, loops })
            }
            Source::Trax(mixer) => Kind::Trax(Box::new(Trax { mixer, block: vec![0.0; BUFFER_LENGTH], len: 0, index: 0, consumed: 0 })),
        };
        let voice = Voice { id, kind, volume, fade: None, phase: 0.0, prev: [0.0; 2], next: None, primed: false, ended: false };
        self.lock().voices.push(voice);
        id
    }

    pub fn set_volume(&mut self, id: VoiceId, volume: f32) {
        if let Some(v) = self.lock().voices.iter_mut().find(|v| v.id == id) {
            v.volume = volume;
        }
    }

    pub fn stop(&mut self, id: VoiceId) {
        self.lock().voices.retain(|v| v.id != id);
    }

    pub fn fade_out(&mut self, id: VoiceId, seconds: f64) {
        let mut mixer = self.lock();
        let rate = mixer.rate as f64;
        if let Some(v) = mixer.voices.iter_mut().find(|v| v.id == id)
            && v.fade.is_none()
        {
            let total = (seconds.max(0.0) * rate).max(0.0);
            v.fade = Some(Fade { total, left: total });
        }
    }

    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.lock().voices.iter().any(|v| v.id == id)
    }

    pub fn update(&mut self, seconds: f64, finished: &mut Vec<VoiceId>) {
        let mut mixer = self.lock();
        if self.device.is_none() {
            mixer.advance(seconds);
        }
        finished.append(&mut mixer.finished);
    }

    #[cfg(test)]
    fn render(&mut self, out: &mut [f32], channels: usize) {
        self.lock().render(out, channels);
    }
}

fn name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|description| description.name().to_string())
}

pub fn device_names() -> Vec<String> {
    let devices = cpal::default_host().output_devices().map_err(|e| log::warn!("audio devices: {e}"));
    let mut names: Vec<String> = devices.into_iter().flatten().filter_map(|device| name(&device)).collect();
    names.dedup();
    names
}

fn start_device(mixer: Arc<Mutex<Mixer>>, device: Option<String>) -> Result<(u32, Sender<()>), String> {
    let (ready_tx, ready_rx) = channel();
    let (stop_tx, stop_rx) = channel::<()>();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || match build(mixer, device.as_deref()) {
            Ok((stream, rate)) => {
                let _ = ready_tx.send(Ok(rate));
                let _ = stop_rx.recv();
                drop(stream);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| e.to_string())?;
    let rate = ready_rx.recv().map_err(|e| e.to_string())??;
    Ok((rate, stop_tx))
}

fn build(mixer: Arc<Mutex<Mixer>>, wanted: Option<&str>) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let chosen = wanted.and_then(|wanted| host.output_devices().ok()?.find(|device| name(device).as_deref() == Some(wanted)));
    let device = chosen.or_else(|| host.default_output_device()).ok_or("no default output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config = supported.config();
    let rate = config.sample_rate;
    let stream = match supported.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config, mixer),
        SampleFormat::I16 => stream::<i16>(&device, config, mixer),
        SampleFormat::U16 => stream::<u16>(&device, config, mixer),
        SampleFormat::I32 => stream::<i32>(&device, config, mixer),
        other => Err(format!("unsupported sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    let mut scratch: Vec<f32> = Vec::new();
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _| {
                scratch.resize(out.len(), 0.0);
                match mixer.lock() {
                    Ok(mut m) => m.render(&mut scratch, channels),
                    Err(_) => scratch.fill(0.0),
                }
                for (o, s) in out.iter_mut().zip(&scratch) {
                    *o = T::from_sample(*s);
                }
            },
            |e| log::warn!("audio stream: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trax::{Frequency, Note, Range, Scale, Sequence, TraxSampleData};

    fn clip(values: &[f32]) -> Source {
        Source::Clip { pcm: Arc::new(Pcm::mono(values.to_vec())), offset: 0.0, loops: 0 }
    }

    #[test]
    fn clip_plays_at_volume_and_finishes() {
        let mut out = Output::headless();
        let id = out.play(clip(&[0.5, 0.25, -0.5]), 0.5);
        let mut buf = vec![0.0f32; 10];
        out.render(&mut buf, 2);
        assert_eq!(&buf[..6], &[0.25, 0.25, 0.125, 0.125, -0.25, -0.25]);
        assert_eq!(&buf[6..], &[0.0; 4]);
        let mut done = Vec::new();
        out.update(0.0, &mut done);
        assert_eq!(done, vec![id]);
    }

    #[test]
    fn voices_sum_and_clip() {
        let mut out = Output::headless();
        out.play(clip(&[0.75; 4]), 1.0);
        out.play(clip(&[0.75; 4]), 1.0);
        let mut buf = vec![0.0f32; 4];
        out.render(&mut buf, 1);
        assert_eq!(buf, vec![1.0; 4]);
    }

    #[test]
    fn the_gain_scales_the_whole_mix() {
        let mut out = Output::headless();
        out.play(clip(&[0.8; 4]), 1.0);
        out.set_gain(0.5);
        let mut buf = vec![0.0f32; 2];
        out.render(&mut buf, 1);
        assert_eq!(buf, vec![0.4; 2]);
        out.set_gain(0.0);
        out.render(&mut buf, 1);
        assert_eq!(buf, vec![0.0; 2]);
    }

    #[test]
    fn loops_replay_the_clip() {
        let mut out = Output::headless();
        out.play(Source::Clip { pcm: Arc::new(Pcm::mono(vec![0.5, -0.5])), offset: 0.0, loops: 1 }, 1.0);
        let mut buf = vec![0.0f32; 5];
        out.render(&mut buf, 1);
        assert_eq!(buf, vec![0.5, -0.5, 0.5, -0.5, 0.0]);
    }

    #[test]
    fn headless_clock_finishes_voices_after_their_length() {
        let mut out = Output::headless();
        let id = out.play(clip(&vec![0.1; SAMPLE_RATE as usize]), 1.0);
        let mut done = Vec::new();
        out.update(0.5, &mut done);
        assert!(done.is_empty() && out.is_playing(id));
        out.update(0.6, &mut done);
        assert_eq!(done, vec![id]);
    }

    #[test]
    fn fade_out_ramps_to_silence_then_completes() {
        let sample = Arc::new(TraxSampleData::new(1, &vec![0.5; 40000], Frequency::Khz44, Scale::Bit16));
        let sequence = Sequence { channels: vec![vec![Note { start: 0, sample }]], length: 40000 };
        let mut out = Output::headless();
        let id = out.play(Source::Trax(TraxMixer::new(sequence, Range { start: 0, end: 40000, fade_in: 0, fade_out: 0 })), 1.0);
        out.fade_out(id, 4.0 / SAMPLE_RATE as f64);
        let mut buf = vec![0.0f32; 6];
        out.render(&mut buf, 1);
        assert!(buf[0] > 0.49 && buf[1] < buf[0] && buf[3] < buf[2]);
        assert_eq!(&buf[4..], &[0.0, 0.0]);
        let mut done = Vec::new();
        out.update(0.0, &mut done);
        assert_eq!(done, vec![id]);
    }
}
