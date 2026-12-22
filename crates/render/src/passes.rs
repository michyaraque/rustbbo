use crate::Renderer;
use crate::gpu_timer::Timing;
use crate::prepare::SceneCut;
use crate::quad::Blend;

impl Renderer {
    fn pipeline(&self, blend: Blend) -> &wgpu::RenderPipeline {
        match blend {
            Blend::Normal | Blend::Add => &self.normal,
            Blend::Darken => &self.darken,
            Blend::Multiply => &self.multiply,
        }
    }

    pub fn draw(&mut self, target: &wgpu::TextureView) {
        let composite_at = self.composite_at;
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.instances.write(&mut encoder, &self.staging);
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
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("room"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(self.clear_color), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: self.active_timer().and_then(|t| t.writes()),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let end = self.batches.len();
            match &self.scene_cut {
                None => self.draw_room(&mut pass, end),
                Some(cut) => {
                    if self.scene.room_target().is_none() {
                        self.draw_room(&mut pass, cut.at);
                    }
                    self.scene.composite(&mut pass, &cut.filter);
                    self.draw_batches(&mut pass, cut.at..end);
                }
            }
        }
        let timed = self.active_timer().is_some_and(|t| t.writes().is_some());
        if let Some(timer) = self.active_timer() {
            timer.resolve(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        self.instances.recall();
        if let Some(timer) = self.timer.as_mut().filter(|_| self.timing == Timing::On) {
            timer.after_submit(&self.device, timed);
        }
        if self.staging.capacity() > 65536 && self.staging.len() < 4096 {
            self.staging.shrink_to(4096);
        }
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

    fn draw_scene(&self, encoder: &mut wgpu::CommandEncoder, cut: SceneCut) {
        if let Some(view) = self.scene.room_target() {
            self.draw_room(&mut Self::begin_pass(encoder, view, self.clear_color), cut.at);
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
