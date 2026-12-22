#[cfg(not(target_family = "wasm"))]
#[path = "native.rs"]
mod host;
#[cfg(target_family = "wasm")]
#[path = "web.rs"]
mod host;

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

pub(crate) use self::host::{Device, allowed, start};
use crate::output::Mixer;

fn name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|description| description.name().to_string())
}

pub fn names() -> Vec<String> {
    let devices = cpal::default_host().output_devices().map_err(|e| log::warn!("audio devices: {e}"));
    let mut found: Vec<String> = devices.into_iter().flatten().filter_map(|device| name(&device)).collect();
    found.dedup();
    found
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
