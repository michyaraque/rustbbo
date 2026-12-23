use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const READY: u8 = 2;
const BYTES: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Timing {
    #[default]
    Off,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Whole,
    First,
    Last,
}

pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    state: Arc<AtomicU8>,
    period_ns: f32,
    last_ms: Option<f32>,
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let queries =
            device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("frame timer"), ty: wgpu::QueryType::Timestamp, count: 2 });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timer resolve"),
            size: BYTES,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timer readback"),
            size: BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let period_ns = queue.get_timestamp_period();
        Some(Self { queries, resolve, readback, state: Arc::new(AtomicU8::new(IDLE)), period_ns, last_ms: None })
    }

    pub(crate) fn writes(&self, part: Part) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        (self.state.load(Ordering::Acquire) == IDLE).then_some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: (part != Part::Last).then_some(0),
            end_of_pass_write_index: (part != Part::First).then_some(1),
        })
    }

    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.state.load(Ordering::Acquire) != IDLE {
            return;
        }
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, BYTES);
    }

    pub fn after_submit(&mut self, timed: bool) {
        if timed && self.state.load(Ordering::Acquire) == IDLE {
            self.state.store(MAPPING, Ordering::Release);
            let state = self.state.clone();
            self.readback.map_async(wgpu::MapMode::Read, .., move |result| {
                state.store(if result.is_ok() { READY } else { IDLE }, Ordering::Release);
            });
        }
        if self.state.load(Ordering::Acquire) == READY {
            if let Ok(view) = self.readback.get_mapped_range(..) {
                let start = u64::from_le_bytes(view[0..8].try_into().unwrap_or_default());
                let end = u64::from_le_bytes(view[8..16].try_into().unwrap_or_default());
                if end > start {
                    self.last_ms = Some((end - start) as f32 * self.period_ns / 1_000_000.0);
                }
            }
            self.readback.unmap();
            self.state.store(IDLE, Ordering::Release);
        }
    }

    pub fn last_ms(&self) -> Option<f32> {
        self.last_ms
    }
}
