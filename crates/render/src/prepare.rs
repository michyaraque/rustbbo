use crate::atlas::Writes;
use crate::canvas::Redraw;
use crate::damage::{Drawn, Placed};
use crate::instance::{Globals, Instance};
use crate::lighting::{Frame, LightPass, QuadLayouts};
use crate::quad::{Blend, DrawList, Quad};
use crate::scene::SceneFilter;
use crate::stretch::{Change, Fitted, Magnification};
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
    pub(crate) room: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    size: (u32, u32),
    zoom: u32,
    proxy: Option<([f32; 2], f32)>,
    composite_at: Option<usize>,
    scene: Option<SceneCut>,
    atlas: u64,
}

impl Shown {
    fn is_whole(&self) -> bool {
        self.composite_at.is_none() && self.scene.is_none()
    }

    fn differs_only_in_quads(&self, other: &Self) -> bool {
        (self.size, self.zoom) == (other.size, other.zoom)
    }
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

    fn stage(&mut self, q: &Quad, split: bool, proxied: bool) -> bool {
        let Some(instance) = self.atlas.instance(q, self.filter_table.index(q.filter)) else { return false };
        let i = self.staging.len() as u32;
        let (instance, blend) = match q.blend {
            Blend::Add => (instance.additive(), Blend::Normal),
            blend => (instance, blend),
        };
        self.staging.push(instance);
        let batches = if proxied { &mut self.proxy_batches } else { &mut self.batches };
        match batches.last_mut() {
            Some(b) if b.blend == blend && b.range.end == i && !split => b.range.end = i + 1,
            _ => batches.push(Batch { blend, range: i..i + 1 }),
        }
        true
    }

    fn place(&mut self, list: &DrawList, index: usize) {
        let Some(lighting) = &list.scene.filter.lighting else { return };
        let own = index.checked_sub(list.scene.quads.start).and_then(|own| list.scene.surfaces.get(own));
        let quad = index.checked_sub(list.scene.quads.start);
        self.staged.surface(&lighting.projection, own.copied().unwrap_or_default(), quad, list.quads[index].blend);
    }

    fn prepare_lighting(&mut self, frame: Frame) {
        let Some(cut) = self.scene_cut.as_ref().filter(|cut| cut.filter.repaints()) else {
            if let Some(pass) = &mut self.lighting {
                pass.release();
            }
            return;
        };
        let layouts = QuadLayouts { globals: &self.globals_layout, pages: self.atlas.layout(), filters: &self.filters };
        let pass = self.lighting.get_or_insert_with(|| LightPass::new(&self.device, self.format, &layouts));
        pass.prepare(&self.device, &self.queue, frame, cut.filter.lighting.as_ref(), cut.filter.grade.as_ref(), &self.staged);
    }

    fn follow_on_canvas(&mut self, shown: Shown, filters_changed: bool) {
        let canvas = &mut self.canvas;
        if !shown.is_whole() {
            return canvas.release();
        }
        canvas.fit(&self.device, shown.size);
        let held = canvas.holds.replace(shown);
        let old = Drawn { instances: &self.shown_staging, placed: &canvas.shown_placed };
        let new = Drawn { instances: &self.staging, placed: &canvas.placed };
        match &self.atlas.writes {
            Writes::Noted(written) if !filters_changed && held.is_some_and(|held| held.differs_only_in_quads(&shown)) => {
                canvas.damage.compare(old, new, written);
                canvas.damage.limit(shown.size);
            }
            _ => canvas.damage.cover(shown.size),
        }
    }

    pub fn prepare(&mut self, size: (u32, u32), zoom: impl Into<Magnification>, list: &DrawList) -> bool {
        let Fitted { size, zoom, change } = self.stretch.fit(&self.device, &self.queue, size, zoom.into());
        if change == Change::Other {
            self.invalidate();
        }
        self.atlas.shrink(&self.device, &self.queue);
        std::mem::swap(&mut self.staging, &mut self.shown_staging);
        std::mem::swap(&mut self.batches, &mut self.shown_batches);
        std::mem::swap(&mut self.staged, &mut self.shown_staged);
        self.staged.clear();
        std::mem::swap(&mut self.proxy_batches, &mut self.shown_proxy_batches);
        std::mem::swap(&mut self.canvas.placed, &mut self.canvas.shown_placed);
        self.canvas.placed.clear();
        self.staging.clear();
        self.batches.clear();
        self.proxy_batches.clear();
        self.filter_table.sync(list.filters());
        let proxy = list.proxy.as_ref().filter(|h| !h.quads.is_empty() && h.quads.end <= list.quads.len());
        if let Some(h) = proxy {
            for index in h.quads.clone() {
                if self.stage(&list.quads[index], false, true) {
                    self.place(list, index);
                }
            }
        }
        let keeps_canvas = self.redraw == Redraw::OnlyChanges;
        let filtered = Some(&list.scene).filter(|s| s.filter.is_active() && s.quads.end <= list.quads.len());
        let mut room = proxy.map_or((u32::MAX, 0), |_| (0, self.staging.len() as u32));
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
            let is_staged = self.stage(q, split, false);
            if is_staged && keeps_canvas {
                self.canvas.placed.push(Placed::of(q, zoom, size));
            }
            if is_staged && scene_at.is_none() && filtered.is_some() {
                self.place(list, index);
                if proxy.is_none() && list.scene.quads.contains(&index) {
                    let own = self.staging.len() as u32 - 1;
                    room = (room.0.min(own), own + 1);
                }
            }
        }
        self.composite_at = proxy.map(|_| composite_at.unwrap_or(self.batches.len()));
        self.scene_cut = filtered.map(|scene| {
            let first = self.staging.len() as u32;
            for q in scene.lit(&list.quads) {
                let q = proxy.map_or(q, |h| scene::scaled_about(q, h.pivot, h.scale));
                self.staging.extend(self.atlas.instance(&q, 0));
            }
            if let Some(lighting) = &scene.filter.lighting {
                self.staged.light(&lighting.projection, proxy.map(|h| (h.pivot, h.scale)), scene, &list.quads);
            }
            let lit = (first, self.staging.len() as u32);
            SceneCut { at: scene_at.unwrap_or(self.batches.len()), filter: scene.filter, lit, room: (room.0.min(room.1), room.1) }
        });
        let shown = Shown {
            size,
            zoom,
            proxy: proxy.map(|h| (h.pivot, h.scale)),
            composite_at: self.composite_at,
            scene: self.scene_cut,
            atlas: self.atlas.generation(),
        };
        let filters = self.filter_table.changes();
        let same = filters.is_none()
            && self.shown == Some(shown)
            && self.batches == self.shown_batches
            && self.proxy_batches == self.shown_proxy_batches
            && self.staged.is_same(&self.shown_staged)
            && bytemuck::cast_slice::<Instance, u8>(&self.staging) == bytemuck::cast_slice::<Instance, u8>(&self.shown_staging);
        let filters_changed = filters.is_some();
        if let Some(bytes) = filters {
            self.queue.write_buffer(&self.filters, 0, bytes);
        }
        let is_on_screen = self.shown.replace(shown).is_some();
        if keeps_canvas {
            self.follow_on_canvas(shown, filters_changed);
        }
        self.atlas.writes.forget();
        if same {
            return false;
        }
        self.instances.follow(&self.device, &self.shown_staging, &self.staging);
        if is_on_screen && self.canvas.holds.is_some() && self.canvas.damage.areas().is_empty() {
            return false;
        }
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let z = zoom.max(1) as f32;
        let g = Globals { scale: [2.0 * z / w, 2.0 * z / h], offset: [0.0, 0.0] };
        if self.written_globals != Some(g) {
            self.written_globals = Some(g);
            self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        }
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
        self.prepare_lighting(Frame { size, zoom, turned: proxy.map(|h| (h.pivot, h.scale)) });
        true
    }
}
