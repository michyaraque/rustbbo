use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use platform::clock::{Duration, Instant};
use platform::task;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use super::attempts::Attempts;
use super::gpu::{Gpu, Opening, Proof};
use super::stages::Accepts;
use crate::engine::options::Display;

const REFILL_PATIENCE: Duration = Duration::from_secs(3);
const CARD_PATIENCE: Duration = Duration::from_secs(30);

type Offer = Result<wgpu::Surface<'static>, String>;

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

    pub fn accepts(&self, now: Instant) -> Accepts {
        if now.saturating_duration_since(self.since) < CARD_PATIENCE { Accepts::Cards } else { Accepts::Anything }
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
    screen: OwnedDisplayHandle,
    display: Display,
    accepts: Accepts,
    instances: Sender<wgpu::Instance>,
    offers: async_channel::Receiver<Offer>,
) -> Result<Gpu, String> {
    let mut attempts = Attempts::default();
    let opening = Opening { window, screen, display, attempts: &mut attempts, accepts, proof: Proof::Device };
    opening
        .run(async |instance: &wgpu::Instance| {
            instances.send(instance.clone()).map_err(|_| "nobody waits for it")?;
            offers.recv().await.map_err(|_| "the window gave no surface")?
        })
        .await
}

impl Reopening {
    pub fn begin(window: Arc<Window>, screen: OwnedDisplayHandle, display: Display, accepts: Accepts) -> Self {
        let (ask, instances) = channel();
        let (offers, offered) = async_channel::bounded(1);
        let (sender, opened) = channel();
        task::spawn("graphics", async move || {
            let _ = sender.send(open(window, screen, display, accepts, ask, offered).await);
        });
        Self { instances, offers, opened }
    }

    pub fn poll(&self, window: &Arc<Window>) -> Option<Result<Gpu, String>> {
        if let Ok(instance) = self.instances.try_recv() {
            let surface = instance.create_surface(window.clone()).map_err(|e| format!("graphics surface: {e}"));
            let _ = self.offers.try_send(surface);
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
        assert_eq!(outage.accepts(start + Duration::from_secs(3)), Accepts::Cards);
        assert_eq!(outage.accepts(start + CARD_PATIENCE), Accepts::Anything);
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
