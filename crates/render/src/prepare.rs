use crate::instance::{Globals, Instance};
use crate::quad::{Blend, DrawList, Quad};
use crate::scene::SceneFilter;
use crate::{Renderer, scene};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Batch {
    pub(crate) blend: Blend,
    pub(crate) range: std::ops::Range<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SceneCut {
    pub(crate) at: usize,
    pub(crate) filter: SceneFilter,
    pub(crate) lit: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    size: (u32, u32),
    zoom: u32,
    proxy: Option<([f32; 2], f32)>,
    composite_at: Option<usize>,
    scene: Option<SceneCut>,
    atlas: u64,
    clear: wgpu::Color,
}

impl Renderer {
    pub(crate) fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: capacity * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn stage(&mut self, q: &Quad, page_size: u32, split: bool, proxied: bool) {
        let i = self.staging.len() as u32;
        self.staging.push(Instance::of(q, page_size, self.filter_table.index(q.filter)));
        let batches = if proxied { &mut self.proxy_batches } else { &mut self.batches };
        match batches.last_mut() {
            Some(b) if b.blend == q.blend && b.range.end == i && !split => b.range.end = i + 1,
            _ => batches.push(Batch { blend: q.blend, range: i..i + 1 }),
        }
    }

    pub fn prepare(&mut self, size: (u32, u32), zoom: u32, list: &DrawList) -> bool {
        self.atlas.shrink(&self.device, &self.queue);
        let page_size = self.atlas.page_size;
        std::mem::swap(&mut self.staging, &mut self.shown_staging);
        std::mem::swap(&mut self.batches, &mut self.shown_batches);
        std::mem::swap(&mut self.proxy_batches, &mut self.shown_proxy_batches);
        self.staging.clear();
        self.batches.clear();
        self.proxy_batches.clear();
        self.filter_table.sync(list.filters());
        let proxy = list.proxy.as_ref().filter(|h| !h.quads.is_empty() && h.quads.end <= list.quads.len());
        if let Some(h) = proxy {
            for q in &list.quads[h.quads.clone()] {
                if self.atlas.contains(q.tex.page) {
                    self.stage(q, page_size, false, true);
                }
            }
        }
        let filtered = Some(&list.scene).filter(|s| s.filter.is_active() && s.quads.end <= list.quads.len());
        let (mut composite_at, mut scene_at) = (None, None);
        for (index, q) in list.quads.iter().enumerate() {
            if proxy.is_some_and(|h| h.quads.contains(&index)) {
                continue;
            }
            let mut split = false;
            if proxy.is_some_and(|h| index >= h.quads.end) && composite_at.is_none() {
                composite_at = Some(self.batches.len());
                split = true;
            }
            if filtered.is_some_and(|s| index >= s.quads.end) && scene_at.is_none() {
                scene_at = Some(self.batches.len());
                split = true;
            }
            if self.atlas.contains(q.tex.page) {
                self.stage(q, page_size, split, false);
            }
        }
        self.composite_at = proxy.map(|_| composite_at.unwrap_or(self.batches.len()));
        self.scene_cut = filtered.map(|scene| {
            let first = self.staging.len() as u32;
            for q in scene.lit(&list.quads).filter(|q| self.atlas.contains(q.tex.page)) {
                let q = proxy.map_or(q, |h| scene::scaled_about(q, h.pivot, h.scale));
                self.staging.push(Instance::of(&q, page_size, 0));
            }
            SceneCut { at: scene_at.unwrap_or(self.batches.len()), filter: scene.filter, lit: (first, self.staging.len() as u32) }
        });
        let shown = Shown {
            size,
            zoom,
            proxy: proxy.map(|h| (h.pivot, h.scale)),
            composite_at: self.composite_at,
            scene: self.scene_cut,
            atlas: self.atlas.generation(),
            clear: self.clear_color,
        };
        let filters = self.filter_table.changes();
        let same = filters.is_none()
            && self.shown == Some(shown)
            && self.batches == self.shown_batches
            && self.proxy_batches == self.shown_proxy_batches
            && bytemuck::cast_slice::<Instance, u8>(&self.staging) == bytemuck::cast_slice::<Instance, u8>(&self.shown_staging);
        if let Some(bytes) = filters {
            self.queue.write_buffer(&self.filters, 0, bytes);
        }
        self.shown = Some(shown);
        if same {
            return false;
        }
        let needed = self.staging.len() as u64;
        if needed > self.instance_capacity {
            self.instance_capacity = needed.next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
        }
        if needed > 0 {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let z = zoom.max(1) as f32;
        let g = Globals { scale: [2.0 * z / w, 2.0 * z / h], offset: [0.0, 0.0] };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        match proxy {
            Some(h) => self.proxy.prepare(&self.device, &self.queue, size, zoom, h.pivot, h.scale),
            None => self.proxy.release(),
        }
        match &self.scene_cut {
            Some(cut) => {
                let mask = if cut.lit.0 < cut.lit.1 { scene::Mask::Used } else { scene::Mask::Unused };
                self.scene.prepare(&self.device, &self.queue, size, zoom, &cut.filter, mask);
            }
            None => self.scene.release(),
        }
        true
    }
}
