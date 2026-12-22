use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Renderer;
use crate::atlas::Region;

#[derive(Debug, Clone, Default)]
pub(crate) struct Loss(Arc<AtomicBool>);

impl Loss {
    fn happened(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn note(&self) {
        self.0.store(true, Ordering::Release);
    }
}

impl Renderer {
    pub fn is_lost(&self) -> bool {
        self.loss.happened()
    }

    pub fn on_loss(&self, tell: impl Fn(wgpu::DeviceLostReason, String) + Send + 'static) {
        let loss = self.loss.clone();
        self.device.set_device_lost_callback(move |reason, message| {
            loss.note();
            tell(reason, message);
        });
    }

    pub fn emptied(&self) -> Self {
        let fresh = Self::with_loss(self.device.clone(), self.queue.clone(), self.format, self.loss.clone());
        Self { clear_color: self.clear_color, ..fresh }
    }

    pub fn inherit(&mut self, lost: Self) {
        self.atlas.inherit(&self.device, lost.atlas);
        self.white = lost.white;
        self.atlas.write(&self.queue, self.white, &[u8::MAX; 4]);
        self.clear_color = lost.clear_color;
        self.invalidate();
    }

    pub fn refill(&mut self, region: &Region, premultiplied_rgba: &[u8]) {
        self.atlas.write(&self.queue, region.rect, premultiplied_rgba);
        self.invalidate();
    }
}
