use std::io::Cursor;

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::SAMPLE_RATE;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pcm {
    pub channels: usize,
    pub data: Vec<f32>,
}

impl Pcm {
    pub fn mono(data: Vec<f32>) -> Self {
        Self { channels: 1, data }
    }

    pub fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1)
    }

    pub fn duration(&self) -> f64 {
        self.frames() as f64 / SAMPLE_RATE as f64
    }

    pub fn channel(&self, index: usize) -> impl Iterator<Item = f32> + '_ {
        let channels = self.channels.max(1);
        let index = index.min(channels - 1);
        self.data.iter().skip(index).step_by(channels).copied()
    }

    pub fn heap_bytes(&self) -> usize {
        self.data.capacity() * std::mem::size_of::<f32>()
    }
}

pub fn decode(bytes: Vec<u8>) -> Result<Pcm, String> {
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| e.to_string())?;
    let track = format.default_track(TrackType::Audio).ok_or("no audio track")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err("no audio codec parameters".into());
    };
    let mut decoder =
        symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut channels: Vec<Vec<f32>> = Vec::new();
    let mut rate = 0;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        rate = decoded.spec().rate();
        decoded.copy_to_vecs_planar::<f32>(&mut planes);
        if channels.len() < planes.len().min(2) {
            channels.resize_with(planes.len().min(2), Vec::new);
        }
        for (out, plane) in channels.iter_mut().zip(&planes) {
            out.extend_from_slice(plane);
        }
    }
    if channels.is_empty() || rate == 0 {
        return Err("no audio decoded".into());
    }
    Ok(interleave(&channels, rate))
}

fn interleave(channels: &[Vec<f32>], rate: u32) -> Pcm {
    let frames = channels.iter().map(Vec::len).min().unwrap_or(0);
    let out_frames = if rate == SAMPLE_RATE { frames } else { (frames as u64 * SAMPLE_RATE as u64 / rate as u64) as usize };
    let mut data = Vec::with_capacity(out_frames * channels.len());
    for i in 0..out_frames {
        for channel in channels {
            data.push(resampled(&channel[..frames], i, rate));
        }
    }
    Pcm { channels: channels.len(), data }
}

fn resampled(samples: &[f32], index: usize, rate: u32) -> f32 {
    if rate == SAMPLE_RATE {
        return samples[index];
    }
    let at = index as f64 * rate as f64 / SAMPLE_RATE as f64;
    let i = at.floor() as usize;
    let j = (i + 1).min(samples.len() - 1);
    let (a, b) = (samples[i.min(samples.len() - 1)], samples[j]);
    a + (b - a) * (at - i as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_interleave_and_resample_to_the_output_rate() {
        let pcm = interleave(&[vec![0.0, 1.0, 0.0, 1.0], vec![0.5; 4]], 22050);
        assert_eq!(pcm.channels, 2);
        assert_eq!(pcm.frames(), 8);
        assert_eq!(pcm.channel(0).take(3).collect::<Vec<_>>(), vec![0.0, 0.5, 1.0]);
        assert!(pcm.channel(1).all(|v| v == 0.5));
    }

    #[test]
    fn garbage_fails_to_decode() {
        assert!(decode(vec![1, 2, 3, 4]).is_err());
    }
}
