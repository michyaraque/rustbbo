use std::ops::Range;

use wgpu::util::StagingBelt;

use crate::Renderer;
use crate::instance::Instance;

const FIRST_CAPACITY: u64 = 4096;
const CHUNK: u64 = 256 * 1024;
const ALIGNMENT: wgpu::BufferSize = wgpu::BufferSize::new(wgpu::COPY_BUFFER_ALIGNMENT).expect("an alignment is never zero");
const STRIDE: u64 = std::mem::size_of::<Instance>() as u64;

pub(crate) struct Instances {
    buffer: wgpu::Buffer,
    capacity: u64,
    belt: StagingBelt,
    pending: Range<usize>,
}

fn changed(old: &[Instance], new: &[Instance]) -> Range<usize> {
    let differs = |(a, b): (&Instance, &Instance)| bytemuck::bytes_of(a) != bytemuck::bytes_of(b);
    let Some(first) = old.iter().zip(new).position(differs) else { return old.len().min(new.len())..new.len() };
    if old.len() != new.len() {
        return first..new.len();
    }
    let last = old.iter().zip(new).rposition(differs).unwrap_or(first);
    first..last + 1
}

fn joined(a: Range<usize>, b: Range<usize>) -> Range<usize> {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b,
        (_, true) => a,
        _ => a.start.min(b.start)..a.end.max(b.end),
    }
}

impl Instances {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: Renderer::instance_buffer(device, FIRST_CAPACITY),
            capacity: FIRST_CAPACITY,
            belt: StagingBelt::new(device.clone(), CHUNK),
            pending: 0..0,
        }
    }

    pub(crate) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub(crate) fn follow(&mut self, device: &wgpu::Device, old: &[Instance], new: &[Instance]) {
        if new.len() as u64 > self.capacity {
            self.capacity = (new.len() as u64).next_power_of_two();
            self.buffer = Renderer::instance_buffer(device, self.capacity);
            self.pending = 0..new.len();
            return;
        }
        self.pending = joined(self.pending.clone(), changed(old, new));
    }

    pub(crate) fn write(&mut self, encoder: &mut wgpu::CommandEncoder, instances: &[Instance]) {
        let pending = std::mem::take(&mut self.pending);
        let range = pending.start..pending.end.min(instances.len());
        let bytes: &[u8] = bytemuck::cast_slice(instances.get(range.clone()).unwrap_or_default());
        if let Some(size) = wgpu::BufferSize::new(bytes.len() as u64) {
            let staged = self.belt.allocate(size, ALIGNMENT);
            if let Ok(mut view) = staged.get_mapped_range_mut() {
                view.copy_from_slice(bytes);
                encoder.copy_buffer_to_buffer(staged.buffer(), staged.offset(), &self.buffer, range.start as u64 * STRIDE, size.get());
            }
        }
        self.belt.finish();
    }

    pub(crate) fn recall(&mut self) {
        self.belt.recall();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Quad, TexRect};

    fn at(positions: &[f32]) -> Vec<Instance> {
        positions.iter().map(|&x| Instance::of(&Quad::sprite(TexRect::default(), x, 0.0, false), 16, 0)).collect()
    }

    #[test]
    fn only_the_changed_span_is_written() {
        let old = at(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(changed(&old, &at(&[1.0, 9.0, 8.0, 4.0])), 1..3);
        assert_eq!(changed(&old, &at(&[1.0, 2.0, 3.0, 5.0])), 3..4);
        assert_eq!(changed(&old, &at(&[1.0, 2.0, 7.0])), 2..3);
        assert_eq!(changed(&old, &at(&[1.0, 2.0, 3.0, 4.0, 5.0])), 4..5);
        assert!(changed(&old, &old).is_empty() && changed(&old, &at(&[1.0, 2.0])).is_empty());
    }

    #[test]
    fn spans_that_were_not_drawn_yet_wait_for_the_next_write() {
        assert_eq!(joined(0..0, 3..5), 3..5);
        assert_eq!(joined(2..4, 6..9), 2..9);
        assert_eq!(joined(2..4, 0..0), 2..4);
    }
}
