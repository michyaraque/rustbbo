use std::sync::{Arc, Mutex};

use super::build;
use crate::output::Mixer;

pub(crate) struct Device {
    _stream: cpal::Stream,
}

pub(crate) fn allowed() -> bool {
    web_sys::window().is_some_and(|window| window.navigator().user_activation().has_been_active())
}

pub(crate) fn start(mixer: Arc<Mutex<Mixer>>, device: Option<String>) -> Result<(u32, Device), String> {
    build(mixer, device.as_deref()).map(|(stream, rate)| (rate, Device { _stream: stream }))
}
