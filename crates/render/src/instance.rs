use bytemuck::{Pod, Zeroable};

use crate::quad::{ADDITIVE, GREYSCALE, Quad};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Instance {
    origin: [f32; 2],
    axis_x: [f32; 2],
    axis_y: [f32; 2],
    uv_rect: [f32; 4],
    uv_repeat: [f32; 2],
    color: [u8; 4],
    uv_offset: [f32; 2],
    add: [u8; 4],
    clip: [f32; 4],
    filter: u32,
    layer: u32,
    opacity: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Globals {
    pub(crate) scale: [f32; 2],
    pub(crate) offset: [f32; 2],
}

impl Instance {
    pub(crate) fn of(q: &Quad, page_size: u32, filter: u32) -> Self {
        let (clip, clip_mode) = q.clip.encode();
        Self {
            origin: q.origin,
            axis_x: q.axis_x,
            axis_y: q.axis_y,
            uv_rect: q.tex.uv_rect(page_size),
            uv_repeat: q.repeat,
            color: q.color,
            uv_offset: q.offset,
            add: [q.add[0], q.add[1], q.add[2], clip_mode | if q.greyscale { GREYSCALE } else { 0 }],
            clip,
            filter,
            layer: q.tex.page as u32,
            opacity: q.opacity,
        }
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        bytemuck::bytes_of(self) == bytemuck::bytes_of(other)
    }

    pub(crate) fn additive(mut self) -> Self {
        self.add[3] |= ADDITIVE;
        self
    }
}
