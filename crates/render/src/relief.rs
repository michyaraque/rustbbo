use std::sync::Arc;

const BLOCK: usize = 4;
const LEVELS: f32 = 255.0;
const BLOCK_RADIUS: f32 = 0.96;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Relief {
    pub(crate) corner: [f32; 2],
    pub(crate) cells_per_tile: f32,
    pub(crate) size: (u32, u32),
    pub(crate) lowest: f32,
    pub(crate) span: f32,
    heights: Vec<u8>,
    peaks: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Solid {
    pub(crate) top: f32,
    pub(crate) away: [f32; 2],
    pub(crate) radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReliefGrid {
    pub corner: [f32; 2],
    pub cells_per_tile: f32,
    pub size: (u32, u32),
}

impl Relief {
    pub fn new(grid: ReliefGrid, lowest: f32, span: f32, heights: &[[f32; 2]]) -> Self {
        let ReliefGrid { corner, cells_per_tile, size } = grid;
        let level = |height: f32| ((height - lowest) / span * LEVELS) as u8;
        let heights: Vec<u8> = heights.iter().flatten().map(|&height| level(height)).collect();
        let (width, blocks) = (size.0 as usize, (size.0 as usize).div_ceil(BLOCK));
        let mut peaks = vec![0; blocks * (size.1 as usize).div_ceil(BLOCK)];
        for (at, cell) in heights.as_chunks::<2>().0.iter().enumerate() {
            let peak: &mut u8 = &mut peaks[at / width / BLOCK * blocks + at % width / BLOCK];
            *peak = (*peak).max(cell[1]);
        }
        Self { corner, cells_per_tile, size, lowest, span, heights, peaks }
    }

    pub fn everything_at(&self, x: u32, y: u32) -> f32 {
        self.height(self.heights.get((y * self.size.0 + x) as usize * 2).copied().unwrap_or_default())
    }

    fn height(&self, level: u8) -> f32 {
        self.lowest + f32::from(level) / LEVELS * self.span
    }

    pub(crate) fn solids(&self, middle: [f32; 2], around: f32) -> impl Iterator<Item = Solid> {
        let blocks = [self.size.0, self.size.1].map(|side| (side as usize).div_ceil(BLOCK));
        let range = |axis: usize| {
            let block = |at: f32, beyond: f32| {
                let cell = (at - self.corner[axis]) * self.cells_per_tile + beyond;
                ((cell.max(0.0) as usize) / BLOCK).min(blocks[axis].saturating_sub(1))
            };
            block(middle[axis] - around, -1.0)..block(middle[axis] + around, 1.0) + 1
        };
        let (columns, rows) = (range(0), range(1));
        let side = BLOCK as f32 / self.cells_per_tile;
        let from = move |axis: usize, block: usize| self.corner[axis] + (block as f32 + 0.5) * side - middle[axis];
        rows.flat_map(move |row| columns.clone().map(move |column| (row, column))).filter_map(move |(row, column)| {
            let level = self.peaks.get(row * blocks[0] + column).copied().filter(|&level| level > 0)?;
            Some(Solid { top: self.height(level), away: [from(0, column), from(1, row)], radius: side * BLOCK_RADIUS })
        })
    }
}

pub(crate) struct Ground {
    size: (u32, u32),
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    shown: Option<Arc<Relief>>,
}

impl Ground {
    pub(crate) fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("relief"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { size, texture, view, shown: None }
    }

    pub(crate) fn fits(&self, relief: &Relief) -> bool {
        self.size == relief.size
    }

    pub(crate) fn write(&mut self, queue: &wgpu::Queue, relief: &Arc<Relief>) {
        if self.shown.as_ref().is_some_and(|shown| Arc::ptr_eq(shown, relief)) {
            return;
        }
        let (width, height) = self.size;
        queue.write_texture(
            self.texture.as_image_copy(),
            &relief.heights,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 2), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.shown = Some(relief.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_around_a_place_is_known_without_looking_at_every_cell() {
        let mut heights = vec![[0.0, 0.0]; 32 * 32];
        heights[20 * 32 + 9] = [3.0, 2.0];
        let relief = Relief::new(ReliefGrid { corner: [-0.5; 2], cells_per_tile: 4.0, size: (32, 32) }, 0.0, 4.0, &heights);
        assert!((relief.everything_at(9, 20) - 3.0).abs() < 0.02 && relief.everything_at(8, 20) == 0.0);
        let found: Vec<Solid> = relief.solids([2.0, 3.0], 1.6).collect();
        assert!(matches!(found[..], [Solid { top, away: [x, y], .. }] if (top - 2.0).abs() < 0.02 && [x, y] == [0.0, 2.0]), "{found:?}");
        assert_eq!(relief.solids([6.5, 0.5], 1.0).chain(relief.solids([-40.0, 90.0], 1.0)).count(), 0);
    }
}
