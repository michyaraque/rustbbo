use crate::Renderer;
use crate::canvas::Run;
use crate::gpu_timer::{Part, Timing};
use crate::lighting::{LightPass, QuadSource};
use crate::prepare::SceneCut;
use crate::quad::Blend;

const BACKGROUND: wgpu::Color = wgpu::Color::BLACK;
const SKIPPED_QUADS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Direct,
    Copied,
    Shown,
}

impl Renderer {
    fn pipeline(&self, blend: Blend) -> &wgpu::RenderPipeline {
        match blend {
            Blend::Normal | Blend::Add => &self.normal,
            Blend::Darken => &self.darken,
            Blend::Multiply => &self.multiply,
        }
    }

    pub fn draw(&mut self, screen: &wgpu::TextureView) {
        let stretched = self.stretch.view().cloned();
        let target = stretched.as_ref().unwrap_or(screen);
        let composite_at = self.composite_at;
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.instances.write(&mut encoder, &self.staging);
        let way = match self.canvas.holds {
            None => Way::Direct,
            Some(_) if target.texture().usage().contains(wgpu::TextureUsages::COPY_DST) => Way::Copied,
            Some(_) => Way::Shown,
        };
        if way != Way::Direct {
            self.draw_changes(&mut encoder, if way == Way::Shown { Part::First } else { Part::Whole });
        }
        if let (Some(_), Some(view)) = (composite_at, self.proxy.view()) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("zoom proxy scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if !self.proxy_batches.is_empty() {
                pass.set_bind_group(0, &self.proxy.globals_bg, &[]);
                pass.set_bind_group(1, self.atlas.bind_group(), &[]);
                pass.set_vertex_buffer(0, self.instances.buffer().slice(..));
                for b in &self.proxy_batches {
                    pass.set_pipeline(self.pipeline(b.blend));
                    pass.draw(0..6, b.range.clone());
                }
            }
        }
        if let Some(cut) = self.scene_cut {
            self.draw_scene(&mut encoder, cut);
        }
        match way {
            Way::Copied => self.canvas.copy_to(&mut encoder, target.texture()),
            Way::Shown | Way::Direct => self.draw_frame(&mut encoder, target, way),
        }
        if stretched.is_some() {
            self.stretch.show(&mut encoder, screen);
        }
        let timed = self.active_timer().is_some_and(|t| t.writes(Part::Whole).is_some());
        if let Some(timer) = self.active_timer() {
            timer.resolve(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        self.instances.recall();
        if let Some(timer) = self.timer.as_mut().filter(|_| self.timing == Timing::On) {
            timer.after_submit(timed);
        }
        if self.staging.capacity() > 65536 && self.staging.len() < 4096 {
            self.staging.shrink_to(4096);
        }
    }

    fn draw_frame(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, way: Way) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("room"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(BACKGROUND), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.active_timer().and_then(|t| t.writes(if way == Way::Shown { Part::Last } else { Part::Whole })),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let end = self.batches.len();
        match &self.scene_cut {
            None if way == Way::Shown => self.canvas.show(&mut pass),
            None => self.draw_room(&mut pass, end),
            Some(cut) => {
                if self.scene.room_target().is_none() {
                    match self.lighting(cut) {
                        Some((lighting, _)) => lighting.show(&mut pass),
                        None => self.draw_room(&mut pass, cut.at),
                    }
                }
                self.scene.composite(&mut pass, &cut.filter);
                self.draw_batches(&mut pass, cut.at..end);
            }
        }
    }

    fn find_runs(&mut self) {
        let canvas = &mut self.canvas;
        canvas.runs.clear();
        for (area, wanted) in canvas.damage.areas().iter().enumerate() {
            for (batch, quads) in self.batches.iter().enumerate() {
                for i in quads.range.clone().filter(|&i| canvas.placed[i as usize].area.meets(*wanted)) {
                    match canvas.runs.last_mut() {
                        Some(run) if (run.area, run.batch) == (area, batch) && i - run.range.end <= SKIPPED_QUADS => run.range.end = i + 1,
                        _ => canvas.runs.push(Run { area, batch, range: i..i + 1 }),
                    }
                }
            }
        }
    }

    fn draw_changes(&mut self, encoder: &mut wgpu::CommandEncoder, part: Part) {
        self.find_runs();
        let Some(view) = self.canvas.view() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("canvas"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.active_timer().and_then(|t| t.writes(part)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut runs = self.canvas.runs.iter().peekable();
        for (index, area) in self.canvas.damage.areas().iter().enumerate() {
            pass.set_scissor_rect(area.x0, area.y0, area.x1 - area.x0, area.y1 - area.y0);
            self.canvas.erase(&mut pass);
            self.bind_quads(&mut pass);
            while let Some(run) = runs.next_if(|run| run.area == index) {
                pass.set_pipeline(self.pipeline(self.batches[run.batch].blend));
                pass.draw(0..6, run.range.clone());
            }
        }
        drop(pass);
        self.canvas.damage.clear();
    }

    fn begin_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: wgpu::Color) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    fn lighting(&self, cut: &SceneCut) -> Option<(&LightPass, &wgpu::TextureView)> {
        let pass = self.lighting.as_ref().filter(|_| cut.filter.repaints())?;
        Some((pass, pass.room_target()?))
    }

    fn draw_scene(&self, encoder: &mut wgpu::CommandEncoder, cut: SceneCut) {
        let lighting = self.lighting(&cut);
        if let Some((lighting, view)) = lighting {
            self.draw_room(&mut Self::begin_pass(encoder, view, BACKGROUND), cut.at);
            let range = cut.room.0..cut.room.1;
            lighting.run(encoder, &QuadSource { pages: self.atlas.bind_group(), instances: self.instances.buffer(), range });
        }
        if let Some(view) = self.scene.room_target() {
            let mut pass = Self::begin_pass(encoder, view, BACKGROUND);
            match lighting {
                Some((lighting, _)) => lighting.show(&mut pass),
                None => self.draw_room(&mut pass, cut.at),
            }
            drop(pass);
            self.scene.blur(encoder);
        }
        if let Some(view) = self.scene.mask_target() {
            let mut pass = Self::begin_pass(encoder, view, wgpu::Color::BLACK);
            self.bind_quads(&mut pass);
            pass.set_pipeline(&self.normal);
            pass.draw(0..6, cut.lit.0..cut.lit.1);
        }
    }

    fn bind_quads(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.globals_bg, &[]);
        pass.set_bind_group(1, self.atlas.bind_group(), &[]);
        pass.set_vertex_buffer(0, self.instances.buffer().slice(..));
    }

    fn draw_room(&self, pass: &mut wgpu::RenderPass, end: usize) {
        let Some(at) = self.composite_at.filter(|&at| at <= end) else { return self.draw_batches(pass, 0..end) };
        self.draw_batches(pass, 0..at);
        self.proxy.composite(pass);
        self.draw_batches(pass, at..end);
    }

    fn draw_batches(&self, pass: &mut wgpu::RenderPass, range: std::ops::Range<usize>) {
        if range.is_empty() {
            return;
        }
        self.bind_quads(pass);
        for batch in &self.batches[range] {
            pass.set_pipeline(self.pipeline(batch.blend));
            pass.draw(0..6, batch.range.clone());
        }
    }
}
