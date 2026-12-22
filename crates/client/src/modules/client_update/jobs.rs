use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crossbeam_channel::{Receiver, bounded};
use platform::clock::Duration;
use platform::task;
use platform::update::Progress;

use super::machine::Input;
use super::release::Release;
use super::workshop::Workshop;

const LONGEST_STEP: Duration = Duration::from_secs(30);

struct Running {
    done: Receiver<Input>,
    shared: Arc<Shared>,
    told: u8,
}

#[derive(Default)]
struct Shared {
    percent: AtomicU8,
    cancelled: AtomicBool,
}

#[derive(Default)]
pub struct Jobs {
    step: Option<Receiver<Input>>,
    look: Option<Receiver<Input>>,
    download: Option<Running>,
}

fn run(name: &'static str, shop: &Workshop, work: impl FnOnce(&Workshop) -> Input + Send + 'static) -> Receiver<Input> {
    let (sender, done) = bounded(1);
    let shop = shop.clone();
    task::spawn(name, async move || {
        let _ = sender.send(work(&shop));
    });
    done
}

pub fn quietly(shop: &Workshop, work: impl FnOnce(&Workshop) + Send + 'static) {
    let shop = shop.clone();
    task::spawn("update-files", async move || work(&shop));
}

impl Jobs {
    pub fn inspect(&mut self, shop: &Workshop) {
        self.step = Some(run("update-inspect", shop, |shop| {
            let found = shop.inspect();
            Input::Started { kept: found.kept, record: found.record, running: shop.running }
        }));
    }

    pub fn look(&mut self, shop: &Workshop) {
        self.look = Some(run("update-look", shop, |shop| Input::Looked(shop.look().inspect_err(|e| log::info!("update check: {e}")))));
    }

    pub fn download(&mut self, shop: &Workshop, release: Release) {
        self.abandon();
        let shared = Arc::new(Shared::default());
        let theirs = shared.clone();
        let done = run("update-download", shop, move |shop| {
            let done = shop.download(&release, |percent| {
                theirs.percent.store(percent, Ordering::Relaxed);
                if theirs.cancelled.load(Ordering::Relaxed) { Progress::Cancel } else { Progress::Continue }
            });
            if done.is_ok() && theirs.cancelled.load(Ordering::Relaxed) {
                shop.clear();
            }
            Input::Downloaded(done)
        });
        self.download = Some(Running { done, shared, told: 0 });
    }

    pub fn abandon(&mut self) {
        if let Some(running) = self.download.take() {
            running.shared.cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub fn forget_look(&mut self) {
        self.look = None;
    }

    pub fn install(&mut self, shop: &Workshop, version: platform::update::Version) {
        self.step = Some(run("update-install", shop, move |shop| Input::Installed(shop.install(version))));
    }

    pub fn restore(&mut self, shop: &Workshop) {
        self.step = Some(run("update-restore", shop, |shop| Input::Restored(shop.restore())));
    }

    pub fn finish_step(&mut self) {
        if let Some(step) = self.step.take()
            && step.recv_timeout(LONGEST_STEP).is_err()
        {
            log::warn!("the last step of the update did not end");
        }
    }

    pub fn poll(&mut self) -> Option<Input> {
        if let Some(input) = self.step.as_ref().and_then(|step| step.try_recv().ok()) {
            self.step = None;
            return Some(input);
        }
        if let Some(input) = self.look.as_ref().and_then(|look| look.try_recv().ok()) {
            self.look = None;
            return Some(input);
        }
        let running = self.download.as_mut()?;
        if let Ok(input) = running.done.try_recv() {
            self.download = None;
            return Some(input);
        }
        let percent = running.shared.percent.load(Ordering::Relaxed);
        (std::mem::replace(&mut running.told, percent) != percent).then_some(Input::Progressed(percent))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_waits_for_an_install_that_has_begun() {
        let shop = Workshop::open(&[], None).expect("the running version");
        let ended = Arc::new(AtomicBool::new(false));
        let theirs = ended.clone();
        let step = run("slow-step", &shop, move |_| {
            std::thread::sleep(Duration::from_millis(60));
            theirs.store(true, Ordering::SeqCst);
            Input::Installed(Ok(()))
        });
        let mut jobs = Jobs { step: Some(step), ..Jobs::default() };
        jobs.finish_step();
        assert!(ended.load(Ordering::SeqCst));
        assert_eq!(jobs.poll(), None);
    }
}
