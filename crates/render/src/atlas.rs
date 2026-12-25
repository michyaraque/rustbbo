use guillotiere::{AllocId, AtlasAllocator, size2};

use crate::device::settled;
use crate::instance::Instance;
use crate::quad::Quad;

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

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        let meets = |a: u16, a_size: u16, b: u16, b_size: u16| {
            u32::from(a) < u32::from(b) + u32::from(b_size) && u32::from(b) < u32::from(a) + u32::from(a_size)
        };
        self.page == other.page && meets(self.x, self.w, other.x, other.w) && meets(self.y, self.h, other.y, other.h)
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

const NOTED_WRITES: usize = 64;

#[derive(Debug)]
pub(crate) enum Writes {
    Noted(Vec<TexRect>),
    TooMany,
}

impl Writes {
    pub(crate) fn note(&mut self, rect: TexRect) {
        match self {
            Self::Noted(rects) if rects.last() == Some(&rect) => {}
            Self::Noted(rects) if rects.len() < NOTED_WRITES => rects.push(rect),
            _ => *self = Self::TooMany,
        }
    }

    pub(crate) fn forget(&mut self) {
        match self {
            Self::Noted(rects) => rects.clear(),
            Self::TooMany => *self = Self::Noted(Vec::new()),
        }
    }
}

struct Page {
    alloc: AtlasAllocator,
    live: u32,
    layer: u32,
}

pub struct Atlas {
    pages: Vec<Option<Page>>,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    capacity: u32,
    max_layers: u32,
    refused: Option<u32>,
    pub page_size: u32,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    used_bytes: u64,
    generation: u64,
    pub(crate) writes: Writes,
}

const GROW: u32 = 2;
const SPARE: u32 = 2 * GROW;

fn layer_texture(device: &wgpu::Device, size: u32, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("atlas"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

fn accepted_texture(device: &wgpu::Device, size: u32, layers: u32) -> Option<wgpu::Texture> {
    let scopes = [wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation].map(|filter| device.push_error_scope(filter));
    let texture = layer_texture(device, size, layers);
    let refusals: Vec<_> = scopes.into_iter().rev().filter_map(|scope| settled(scope.pop()).flatten()).collect();
    for refusal in &refusals {
        log::warn!("no graphics memory for {layers} pages of images: {refusal}");
    }
    refusals.is_empty().then_some(texture)
}

fn at_layer(texture: &wgpu::Texture, layer: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, ..texture.as_image_copy() }
}

fn bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, texture: &wgpu::Texture) -> wgpu::BindGroup {
    let view =
        texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("atlas"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

pub const MAX_PAGE_SIZE: u32 = 2048;
pub const MAX_PICTURE_SIZE: u32 = MAX_PAGE_SIZE - 2 * PAD as u32;

impl Atlas {
    pub fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let page_size = device.limits().max_texture_dimension_2d.min(MAX_PAGE_SIZE);
        let max_layers = device.limits().max_texture_array_layers.min(u16::MAX as u32 - 1);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let capacity = GROW;
        let texture = layer_texture(device, page_size, capacity);
        let bind_group = bind(device, &layout, &sampler, &texture);
        Self {
            pages: Vec::new(),
            texture,
            bind_group,
            capacity,
            max_layers,
            refused: None,
            page_size,
            layout,
            sampler,
            used_bytes: 0,
            generation: 0,
            writes: Writes::Noted(Vec::new()),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn page_count(&self) -> usize {
        self.pages.iter().flatten().count()
    }

    pub fn resident_bytes(&self) -> u64 {
        self.capacity as u64 * (self.page_size as u64).pow(2) * 4
    }

    pub fn refused_pages(&self) -> Option<u32> {
        self.refused
    }

    #[must_use]
    fn resize(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, capacity: u32) -> bool {
        if self.refused.is_some_and(|refused| capacity >= refused) {
            return false;
        }
        let Some(texture) = accepted_texture(device, self.page_size, capacity) else {
            self.refused = Some(capacity);
            return false;
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("atlas resize") });
        let whole = wgpu::Extent3d { width: self.page_size, height: self.page_size, depth_or_array_layers: 1 };
        for (layer, page) in (0..).zip(self.pages.iter_mut().flatten()) {
            let old = std::mem::replace(&mut page.layer, layer);
            encoder.copy_texture_to_texture(at_layer(&self.texture, old), at_layer(&texture, layer), whole);
        }
        queue.submit([encoder.finish()]);
        self.bind_group = bind(device, &self.layout, &self.sampler, &texture);
        self.texture = texture;
        self.capacity = capacity;
        self.refused = None;
        self.generation += 1;
        true
    }

    fn free_layer(&self) -> u32 {
        (0..).find(|&layer| self.pages.iter().flatten().all(|page| page.layer != layer)).unwrap_or(self.capacity)
    }

    fn open_page(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<usize> {
        let is_full = self.page_count() as u32 >= self.capacity;
        if is_full && (self.capacity >= self.max_layers || !self.resize(device, queue, (self.capacity + GROW).min(self.max_layers))) {
            return None;
        }
        let s = self.page_size as i32;
        let page = Page { alloc: AtlasAllocator::new(size2(s, s)), live: 0, layer: self.free_layer() };
        match self.pages.iter().position(Option::is_none) {
            Some(slot) => {
                self.pages[slot] = Some(page);
                Some(slot)
            }
            None => {
                self.pages.push(Some(page));
                Some(self.pages.len() - 1)
            }
        }
    }

    pub fn insert(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> Option<Region> {
        assert_eq!(rgba.len(), (w * h * 4) as usize, "pixel buffer size");
        let region = self.allocate(device, queue, w, h)?;
        self.write(queue, region.rect, rgba);
        Some(region)
    }

    pub(crate) fn write(&mut self, queue: &wgpu::Queue, rect: TexRect, rgba: &[u8]) {
        let (w, h) = (u32::from(rect.w), u32::from(rect.h));
        if w == 0 || h == 0 {
            return;
        }
        self.writes.note(rect);
        let Some(place) = self.place(rect) else { return };
        queue.write_texture(
            place,
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    pub(crate) fn inherit(&mut self, device: &wgpu::Device, lost: Self) {
        self.texture = layer_texture(device, lost.page_size, lost.capacity);
        self.bind_group = bind(device, &self.layout, &self.sampler, &self.texture);
        self.capacity = lost.capacity;
        self.page_size = lost.page_size;
        self.pages = lost.pages;
        self.used_bytes = lost.used_bytes;
        self.generation = lost.generation + 1;
        self.writes = Writes::TooMany;
    }

    pub(crate) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    fn layer(&self, page: u16) -> Option<u32> {
        self.pages.get(usize::from(page))?.as_ref().map(|page| page.layer)
    }

    pub(crate) fn place(&self, rect: TexRect) -> Option<wgpu::TexelCopyTextureInfo<'_>> {
        let origin = wgpu::Origin3d { x: u32::from(rect.x), y: u32::from(rect.y), z: self.layer(rect.page)? };
        Some(wgpu::TexelCopyTextureInfo { origin, ..self.texture.as_image_copy() })
    }

    pub(crate) fn instance(&self, q: &Quad, filter: u32) -> Option<Instance> {
        Some(Instance::of(q, self.page_size, self.layer(q.tex.page)?, filter))
    }

    pub fn allocate(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32) -> Option<Region> {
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
                let slot = self.open_page(device, queue)?;
                let a = self.pages[slot].as_mut()?.alloc.allocate(size2(pw, ph))?;
                (slot, a)
            }
        };
        self.pages[index].as_mut()?.live += 1;
        self.generation += 1;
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
        self.used_bytes += (w * h * 4) as u64;
        self.writes.note(region.rect);
        Some(region)
    }

    pub fn remove(&mut self, region: Region) {
        let index = region.rect.page as usize;
        let Some(Some(page)) = self.pages.get_mut(index) else {
            return;
        };
        page.alloc.deallocate(region.id);
        page.live -= 1;
        self.generation += 1;
        self.used_bytes -= region.rect.w as u64 * region.rect.h as u64 * 4;
        if page.live == 0 {
            self.pages[index] = None;
            while matches!(self.pages.last(), Some(None)) {
                self.pages.pop();
            }
        }
    }

    pub fn shrink(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let needed = (self.page_count() as u32).max(1).next_multiple_of(GROW);
        if needed + SPARE <= self.capacity {
            let _ = self.resize(device, queue, needed);
        }
    }

    pub(crate) fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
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

#[cfg(test)]
mod tests {
    use crate::{DrawList, Quad, headless};

    #[test]
    fn an_empty_page_in_the_middle_is_given_back_and_the_others_keep_their_pictures() {
        let Some(mut renderer) = headless() else { return };
        let size = super::MAX_PICTURE_SIZE;
        let colors: Vec<[u8; 4]> = (1..=9).map(|n| [n * 20, 255 - n * 20, n, 255]).collect();
        let mut pictures: Vec<_> =
            colors.iter().map(|color| (*color, renderer.upload(size, size, &color.repeat((size * size) as usize)).expect("upload"))).collect();
        let before = renderer.atlas.capacity;
        for (_, region) in pictures.drain(1..8) {
            renderer.free(region);
        }
        let mut list = DrawList::default();
        for (x, (_, region)) in (0u8..).zip(&pictures) {
            list.push(Quad::sprite(region.rect.sub(0, 0, 1, 1).expect("inside"), f32::from(x), 0.0, false));
        }
        assert_eq!(renderer.render_to_rgba((2, 1), 1, &list), [colors[0], colors[8]].concat());
        assert!(renderer.atlas.capacity + 6 <= before, "{} of {before}", renderer.atlas.capacity);
        let late = renderer.upload(size, size, &[9; 4].repeat((size * size) as usize)).expect("upload");
        list.push(Quad::sprite(late.rect.sub(0, 0, 1, 1).expect("inside"), 2.0, 0.0, false));
        assert_eq!(renderer.render_to_rgba((3, 1), 1, &list)[..8], [colors[0], colors[8]].concat());
    }

    #[test]
    fn a_page_the_card_refuses_leaves_the_pictures_that_were_there() {
        let Some(mut renderer) = headless() else { return };
        let picture = renderer.upload(1, 1, &[255; 4]).expect("upload").rect;
        let (device, queue) = (renderer.device.clone(), renderer.queue.clone());
        let too_many = device.limits().max_texture_array_layers + 1;
        let before = renderer.atlas.capacity;
        assert!(!renderer.atlas.resize(&device, &queue, too_many));
        assert_eq!((renderer.atlas.capacity, renderer.atlas.refused_pages()), (before, Some(too_many)));
        let mut list = DrawList::default();
        list.push(Quad::sprite(picture, 0.0, 0.0, false));
        assert_eq!(renderer.render_to_rgba((1, 1), 1, &list), [255; 4]);
        assert!(renderer.atlas.resize(&device, &queue, before + 1), "a smaller one can still be asked for");
        assert_eq!(renderer.atlas.refused_pages(), None);
    }
}
