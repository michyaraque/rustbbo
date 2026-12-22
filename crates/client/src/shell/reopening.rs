use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use platform::clock::{Duration, Instant};
use platform::task;
use winit::window::Window;

use super::gpu::{self, Gpu};
use crate::engine::options::Display;

const REFILL_PATIENCE: Duration = Duration::from_secs(3);
const CARD_PATIENCE: Duration = Duration::from_secs(30);
const CARD_MISSING: &str = "only software rendering is there yet";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Software {
    Refused,
    Accepted,
}

type Offer = (wgpu::Instance, wgpu::Surface<'static>);

#[derive(Debug)]
pub struct Outage {
    since: Instant,
    refused: Option<String>,
    refill_until: Option<Instant>,
}

impl Outage {
    pub fn new(now: Instant) -> Self {
        Self { since: now, refused: None, refill_until: None }
    }

    pub fn refuse(&mut self, reason: &str) -> bool {
        self.refused.replace(reason.to_string()).as_deref() != Some(reason)
    }

    pub fn reopened(&mut self, now: Instant) {
        self.refill_until = Some(now + REFILL_PATIENCE);
    }

    pub fn waits_for_images(&self, now: Instant) -> bool {
        self.refill_until.is_some_and(|until| now < until)
    }

    pub fn software(&self, now: Instant) -> Software {
        if now.saturating_duration_since(self.since) < CARD_PATIENCE { Software::Refused } else { Software::Accepted }
    }

    pub fn millis(&self, now: Instant) -> u128 {
        now.saturating_duration_since(self.since).as_millis()
    }
}

pub struct Reopening {
    instances: Receiver<wgpu::Instance>,
    offers: async_channel::Sender<Offer>,
    opened: Receiver<Result<Gpu, String>>,
}

async fn open(
    window: Arc<Window>,
    display: Display,
    software: Software,
    instances: Sender<wgpu::Instance>,
    offers: async_channel::Receiver<Offer>,
) -> Result<Gpu, String> {
    let mut reason = gpu::NO_ADAPTER;
    for api in display.api.attempts() {
        instances.send(gpu::instance(api).await).map_err(|_| "nobody waits for it")?;
        let (instance, surface) = offers.recv().await.map_err(|_| "the window gave no surface")?;
        let Some(adapter) = gpu::adapter(&instance, &surface, api).await else { continue };
        if software == Software::Accepted || !gpu::is_software(&adapter) {
            return Gpu::build(window, display, instance, surface, adapter).await;
        }
        reason = CARD_MISSING;
    }
    Err(reason.into())
}

impl Reopening {
    pub fn begin(window: Arc<Window>, display: Display, software: Software) -> Self {
        let (ask, instances) = channel();
        let (offers, offered) = async_channel::bounded(1);
        let (sender, opened) = channel();
        task::spawn("graphics", async move || {
            let _ = sender.send(open(window, display, software, ask, offered).await);
        });
        Self { instances, offers, opened }
    }

    pub fn poll(&self, window: &Arc<Window>) -> Option<Result<Gpu, String>> {
        if let Ok(instance) = self.instances.try_recv() {
            match instance.create_surface(window.clone()) {
                Ok(surface) => {
                    let _ = self.offers.try_send((instance, surface));
                }
                Err(e) => return Some(Err(format!("graphics surface: {e}"))),
            }
        }
        match self.opened.try_recv() {
            Ok(opened) => Some(opened),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("opening the graphics stopped halfway".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_told_once_until_it_changes() {
        let mut outage = Outage::new(Instant::now());
        assert!(outage.refuse("no graphics adapter"));
        assert!(!outage.refuse("no graphics adapter"));
        assert!(outage.refuse("graphics device: busy"));
    }

    #[test]
    fn software_rendering_is_only_taken_when_the_card_does_not_come_back() {
        let start = Instant::now();
        let outage = Outage::new(start);
        assert_eq!(outage.software(start + Duration::from_secs(3)), Software::Refused);
        assert_eq!(outage.software(start + CARD_PATIENCE), Software::Accepted);
    }

    #[test]
    fn the_picture_waits_a_moment_for_its_images() {
        let start = Instant::now();
        let mut outage = Outage::new(start);
        assert!(!outage.waits_for_images(start));
        let reopened = start + Duration::from_secs(5);
        outage.reopened(reopened);
        assert!(outage.waits_for_images(reopened + Duration::from_secs(1)));
        assert!(!outage.waits_for_images(reopened + REFILL_PATIENCE));
        assert_eq!(outage.millis(reopened), 5000);
    }
}
