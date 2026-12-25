use std::ops::Range;

use wgpu::util::StagingBelt;

use crate::Renderer;
use crate::instance::Instance;

const FIRST_CAPACITY: u64 = 4096;
const CHUNK: u64 = 512 * 1024;
const BLOCK: usize = 16;
const JOINED_GAP: usize = 2 * BLOCK;
const ALIGNMENT: wgpu::BufferSize = wgpu::BufferSize::new(wgpu::COPY_BUFFER_ALIGNMENT).expect("an alignment is never zero");
const STRIDE: u64 = std::mem::size_of::<Instance>() as u64;

pub(crate) struct Instances {
    buffer: wgpu::Buffer,
    capacity: u64,
    belt: StagingBelt,
    pending: Vec<Range<usize>>,
}

fn note(pending: &mut Vec<Range<usize>>, changed: Range<usize>) {
    match pending.last_mut() {
        Some(last) if changed.start <= last.end + JOINED_GAP => last.end = last.end.max(changed.end),
        _ => pending.push(changed),
    }
}

fn compare(old: &[Instance], new: &[Instance], pending: &mut Vec<Range<usize>>) {
    let shared = old.len().min(new.len());
    let blocks = old[..shared].chunks(BLOCK).zip(new[..shared].chunks(BLOCK));
    for (block, (a, b)) in blocks.enumerate() {
        if bytemuck::cast_slice::<Instance, u8>(a) != bytemuck::cast_slice::<Instance, u8>(b) {
            let start = block * BLOCK;
            note(pending, start..start + b.len());
        }
    }
    if new.len() > old.len() {
        note(pending, old.len()..new.len());
    }
}

impl Instances {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: Renderer::instance_buffer(device, FIRST_CAPACITY),
            capacity: FIRST_CAPACITY,
            belt: StagingBelt::new(device.clone(), CHUNK),
            pending: Vec::new(),
        }
    }

    pub(crate) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub(crate) fn follow(&mut self, device: &wgpu::Device, old: &[Instance], new: &[Instance]) {
        if new.len() as u64 > self.capacity {
            self.capacity = (new.len() as u64).next_power_of_two();
            self.buffer = Renderer::instance_buffer(device, self.capacity);
            self.pending.clear();
            self.pending.push(0..new.len());
            return;
        }
        let unsent = self.pending.first().zip(self.pending.last()).map(|(first, last)| first.start..last.end);
        self.pending.clear();
        compare(old, new, &mut self.pending);
        if let Some(unsent) = unsent {
            let (start, end) =
                self.pending.iter().fold((unsent.start, unsent.end), |(start, end), run| (start.min(run.start), end.max(run.end)));
            self.pending.clear();
            self.pending.push(start..end);
        }
    }

    pub(crate) fn write(&mut self, encoder: &mut wgpu::CommandEncoder, instances: &[Instance]) {
        for run in self.pending.drain(..) {
            let bytes: &[u8] = bytemuck::cast_slice(instances.get(run.start..run.end.min(instances.len())).unwrap_or_default());
            let Some(size) = wgpu::BufferSize::new(bytes.len() as u64) else { continue };
            let staged = self.belt.allocate(size, ALIGNMENT);
            if let Ok(mut view) = staged.get_mapped_range_mut() {
                view.copy_from_slice(bytes);
                encoder.copy_buffer_to_buffer(staged.buffer(), staged.offset(), &self.buffer, run.start as u64 * STRIDE, size.get());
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
        positions.iter().map(|&x| Instance::of(&Quad::sprite(TexRect::default(), x, 0.0, false), 16, 0, 0)).collect()
    }

    fn ends(runs: &[Range<usize>]) -> Vec<(usize, usize)> {
        runs.iter().map(|run| (run.start, run.end)).collect()
    }

    fn runs(old: &[f32], new: &[f32]) -> Vec<(usize, usize)> {
        let mut pending = Vec::new();
        compare(&at(old), &at(new), &mut pending);
        ends(&pending)
    }

    #[test]
    fn only_the_changed_blocks_are_written() {
        let old = [1.0; 40];
        let mut new = old;
        new[20] = 2.0;
        assert_eq!(runs(&old, &new), [(16, 32)]);
        assert_eq!(runs(&old, &[old.as_slice(), &[3.0]].concat()), [(40, 41)]);
        assert!(runs(&old, &old).is_empty() && runs(&old, &old[..2]).is_empty());
    }

    #[test]
    fn blocks_far_apart_leave_out_what_is_between_them() {
        let old = [0.0; 200];
        let mut new = old;
        for changed in [3, 5, 40, 190] {
            new[changed] = 1.0;
        }
        assert_eq!(runs(&old, &new), [(0, 48), (176, 192)]);
    }

    #[test]
    fn spans_that_were_not_drawn_yet_wait_for_the_next_write() {
        let Some(renderer) = crate::headless() else { return };
        let mut instances = Instances::new(&renderer.device);
        let moved = |place: usize| {
            let mut row = [0.0; 100];
            row[place] = 1.0;
            at(&row)
        };
        let (first, second, third) = (at(&[0.0; 100]), moved(40), moved(80));
        instances.follow(&renderer.device, &first, &second);
        assert_eq!(ends(&instances.pending), [(32, 48)]);
        instances.follow(&renderer.device, &second, &third);
        assert_eq!(ends(&instances.pending), [(32, 96)]);
    }
}
