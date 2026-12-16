use etagere::{AllocId, BucketedAtlasAllocator, size2};

const PAD: i32 = 1;

#[derive(Debug, PartialEq)]
pub struct Region {
    id: AllocId,
    pub rect: TexRect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TexRect {
    pub page: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl TexRect {
    pub fn uv_rect(&self, page_size: u32) -> [f32; 4] {
        let s = page_size as f32;
        [self.x as f32 / s, self.y as f32 / s, self.w as f32 / s, self.h as f32 / s]
    }

    pub fn sub(&self, x: u16, y: u16, w: u16, h: u16) -> Option<TexRect> {
        (x as u32 + w as u32 <= self.w as u32 && y as u32 + h as u32 <= self.h as u32).then(|| TexRect {
            page: self.page,
            x: self.x + x,
            y: self.y + y,
            w,
            h,
        })
    }
}

pub(crate) struct Page {
    alloc: BucketedAtlasAllocator,
    pub texture: wgpu::Texture,
    pub bind_group: wgpu::BindGroup,
    live: u32,
}

pub struct Atlas {
    pub(crate) pages: Vec<Option<Page>>,
    pub page_size: u32,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    used_bytes: u64,
}

impl Atlas {
    pub fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let page_size = device.limits().max_texture_dimension_2d.min(2048);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Self { pages: Vec::new(), page_size, layout, sampler, used_bytes: 0 }
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn page_count(&self) -> usize {
        self.pages.iter().filter(|p| p.is_some()).count()
    }

    pub fn resident_bytes(&self) -> u64 {
        self.page_count() as u64 * (self.page_size as u64).pow(2) * 4
    }

    fn new_page(&self, device: &wgpu::Device) -> Page {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas page"),
            size: wgpu::Extent3d { width: self.page_size, height: self.page_size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atlas page"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let s = self.page_size as i32;
        Page { alloc: BucketedAtlasAllocator::new(size2(s, s)), texture, bind_group, live: 0 }
    }

    pub fn insert(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> Option<Region> {
        assert_eq!(rgba.len(), (w * h * 4) as usize, "pixel buffer size");
        let (pw, ph) = (w.max(1) as i32 + PAD * 2, h.max(1) as i32 + PAD * 2);
        if pw > self.page_size as i32 || ph > self.page_size as i32 {
            return None;
        }
        let mut found = None;
        for (i, page) in self.pages.iter_mut().enumerate() {
            if let Some(page) = page
                && let Some(a) = page.alloc.allocate(size2(pw, ph))
            {
                found = Some((i, a));
                break;
            }
        }
        let (index, alloc) = match found {
            Some(f) => f,
            None => {
                let mut page = self.new_page(device);
                let a = page.alloc.allocate(size2(pw, ph)).expect("fits in an empty page");
                let slot = self.pages.iter().position(Option::is_none).unwrap_or_else(|| {
                    self.pages.push(None);
                    self.pages.len() - 1
                });
                self.pages[slot] = Some(page);
                (slot, a)
            }
        };
        let page = self.pages[index].as_mut().unwrap();
        page.live += 1;
        let region = Region {
            id: alloc.id,
            rect: TexRect {
                page: index as u16,
                x: (alloc.rectangle.min.x + PAD) as u16,
                y: (alloc.rectangle.min.y + PAD) as u16,
                w: w as u16,
                h: h as u16,
            },
        };
        if w > 0 && h > 0 {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &page.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: region.rect.x as u32, y: region.rect.y as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        self.used_bytes += (w * h * 4) as u64;
        Some(region)
    }

    pub fn remove(&mut self, region: Region) {
        let index = region.rect.page as usize;
        let Some(Some(page)) = self.pages.get_mut(index) else {
            return;
        };
        page.alloc.deallocate(region.id);
        page.live -= 1;
        self.used_bytes -= region.rect.w as u64 * region.rect.h as u64 * 4;
        if page.live == 0 {
            self.pages[index] = None;
        }
    }

    pub(crate) fn bind_group(&self, page: u16) -> Option<&wgpu::BindGroup> {
        self.pages.get(page as usize)?.as_ref().map(|p| &p.bind_group)
    }
}

pub fn premultiply(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a == 255 {
            continue;
        }
        px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
        px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
        px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
    }
}
