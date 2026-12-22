use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use super::build;
use crate::output::Mixer;

pub(crate) struct Device {
    _stop: Sender<()>,
}

pub(crate) fn allowed() -> bool {
    true
}

pub(crate) fn start(mixer: Arc<Mutex<Mixer>>, device: Option<String>) -> Result<(u32, Device), String> {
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
    Ok((rate, Device { _stop: stop_tx }))
}
