use bytemuck::{Pod, Zeroable};

pub const MAX_FILTERS: usize = 16;
pub const MAX_AFTER: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorMatrix(pub [f32; 20]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InnerGlow {
    pub color: u32,
    pub alpha: f32,
    pub blur_x: f32,
    pub blur_y: f32,
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filter {
    pub before: Option<ColorMatrix>,
    pub glow: Option<InnerGlow>,
    pub after: [Option<ColorMatrix>; MAX_AFTER],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuMatrix {
    rows: [[f32; 4]; 4],
    offset: [f32; 4],
}

impl GpuMatrix {
    fn of(m: &ColorMatrix) -> Self {
        let v = m.0;
        let row = |i: usize| [v[i], v[i + 1], v[i + 2], v[i + 3]];
        Self { rows: [row(0), row(5), row(10), row(15)], offset: [v[4] / 255.0, v[9] / 255.0, v[14] / 255.0, v[19] / 255.0] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct GpuFilter {
    flags: [f32; 4],
    before: GpuMatrix,
    glow_color: [f32; 4],
    blur: [f32; 4],
    after: [GpuMatrix; MAX_AFTER],
}

fn edge_weight(size: f32) -> f32 {
    let radius = (size - 1.0) / 2.0;
    let inner = radius.ceil() - 1.0;
    ((radius - inner) * 255.0).floor() / 255.0
}

impl GpuFilter {
    fn of(f: &Filter) -> Self {
        let identity = GpuMatrix::zeroed();
        let after_count = f.after.iter().take_while(|m| m.is_some()).count();
        let mut after = [identity; MAX_AFTER];
        for (slot, m) in after.iter_mut().zip(f.after.iter().flatten()) {
            *slot = GpuMatrix::of(m);
        }
        let (glow_color, blur, strength) = match &f.glow {
            Some(g) => {
                let channel = |s: u32| ((g.color >> s) & 255) as f32 / 255.0;
                let clamp = |v: f32| v.clamp(0.0, 255.0);
                let (bx, by) = (clamp(g.blur_x), clamp(g.blur_y));
                (
                    [channel(16), channel(8), channel(0), g.alpha.clamp(0.0, 1.0)],
                    [bx, by, edge_weight(bx), edge_weight(by)],
                    g.strength.clamp(0.0, 255.0),
                )
            }
            None => ([0.0; 4], [0.0; 4], 0.0),
        };
        Self {
            flags: [f32::from(u8::from(f.before.is_some())), f32::from(u8::from(f.glow.is_some())), after_count as f32, strength],
            before: f.before.as_ref().map_or(identity, GpuMatrix::of),
            glow_color,
            blur,
            after,
        }
    }
}

pub(crate) struct FilterTable {
    used: Vec<&'static Filter>,
    uploaded: [Option<&'static Filter>; MAX_FILTERS],
    gpu: [GpuFilter; MAX_FILTERS],
    dirty: bool,
}

impl Default for FilterTable {
    fn default() -> Self {
        Self { used: Vec::with_capacity(MAX_FILTERS), uploaded: [None; MAX_FILTERS], gpu: [GpuFilter::zeroed(); MAX_FILTERS], dirty: true }
    }
}

fn same(a: &'static Filter, b: &'static Filter) -> bool {
    std::ptr::eq(a, b) || *a == *b
}

impl FilterTable {
    pub(crate) fn clear(&mut self) {
        self.used.clear();
    }

    pub(crate) fn index(&mut self, filter: Option<&'static Filter>) -> u32 {
        let Some(filter) = filter else { return 0 };
        if let Some(i) = self.used.iter().position(|f| same(f, filter)) {
            return i as u32 + 1;
        }
        if self.used.len() == MAX_FILTERS {
            log::warn!("more than {MAX_FILTERS} filters in one frame");
            return 0;
        }
        let slot = self.used.len();
        if !self.uploaded[slot].is_some_and(|f| same(f, filter)) {
            self.gpu[slot] = GpuFilter::of(filter);
            self.uploaded[slot] = Some(filter);
            self.dirty = true;
        }
        self.used.push(filter);
        self.used.len() as u32
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.gpu)
    }

    pub(crate) fn changes(&mut self) -> Option<&[u8]> {
        std::mem::take(&mut self.dirty).then(|| bytemuck::cast_slice(&self.gpu))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static A: Filter = Filter { before: None, glow: None, after: [None; MAX_AFTER] };
    static B: Filter = Filter { before: Some(ColorMatrix([0.0; 20])), glow: None, after: [None; MAX_AFTER] };

    #[test]
    fn five_pixel_box_blurs_weigh_every_tap_fully() {
        assert_eq!(edge_weight(5.0), 1.0);
        assert_eq!(edge_weight(4.0), 127.0 / 255.0);
    }

    #[test]
    fn filters_share_slots_per_frame() {
        let mut t = FilterTable::default();
        assert_eq!(t.index(None), 0);
        assert_eq!(t.index(Some(&A)), 1);
        assert_eq!(t.index(Some(&B)), 2);
        assert_eq!(t.index(Some(&A)), 1);
        assert!(t.changes().is_some());
        assert!(t.changes().is_none());
        t.clear();
        assert_eq!(t.index(Some(&A)), 1);
        assert!(t.changes().is_none());
        t.clear();
        assert_eq!(t.index(Some(&B)), 1);
        assert!(t.changes().is_some());
        assert_eq!(std::mem::size_of::<GpuFilter>() % 16, 0);
    }
}
