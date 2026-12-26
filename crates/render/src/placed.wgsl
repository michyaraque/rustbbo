struct View {
    at: vec4<f32>,
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
};

@group(2) @binding(0) var<uniform> view: View;

struct PlacedOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) t: vec2<f32>,
    @location(1) @interpolate(flat) uv_rect: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) add: vec3<f32>,
    @location(4) local: vec2<f32>,
    @location(5) @interpolate(flat) clip: vec4<f32>,
    @location(6) @interpolate(flat) clip_mode: f32,
    @location(7) @interpolate(flat) greyscale: f32,
    @location(8) @interpolate(flat) chain: u32,
    @location(9) @interpolate(flat) layer: u32,
    @location(10) @interpolate(flat) coverage: f32,
    @location(11) @interpolate(flat) surface: vec4<f32>,
};

@vertex
fn vs_placed(@builtin(vertex_index) vi: u32, inst: Instance, @location(12) surface: vec4<f32>, @location(13) order: f32) -> PlacedOut {
    let q = placed(vi, inst);
    return placed_at(q, order * 0.5, surface);
}

@vertex
fn vs_faint(@builtin(vertex_index) vi: u32, inst: Instance, @location(12) surface: vec4<f32>, @location(13) order: f32) -> PlacedOut {
    return placed_at(placed(vi, inst), 0.5 + order * 0.5, surface);
}

fn placed_at(q: VsOut, depth: f32, surface: vec4<f32>) -> PlacedOut {
    return PlacedOut(vec4(q.pos.xy, depth, 1.0), q.t, q.uv_rect, q.color, q.add, q.local, q.clip, q.clip_mode, q.greyscale, q.chain, q.layer, q.coverage, surface);
}

fn solved(a: vec2<f32>, b: vec2<f32>, d: vec2<f32>) -> vec2<f32> {
    let whole = a.x * b.y - a.y * b.x;
    return vec2(d.x * b.y - d.y * b.x, a.x * d.y - a.y * d.x) / whole;
}

@fragment
fn fs_place(in: VsOut, @location(11) @interpolate(flat) surface: vec4<f32>) -> @location(0) vec4<f32> {
    if (shaded(in).a < 0.5) {
        discard;
    }
    return place_of(in, surface);
}

@fragment
fn fs_faint(in: VsOut, @location(11) @interpolate(flat) surface: vec4<f32>) -> @location(0) vec4<f32> {
    if (shaded(in).a < 0.02) {
        discard;
    }
    return place_of(in, surface);
}

fn place_of(in: VsOut, surface: vec4<f32>) -> vec4<f32> {
    let base = surface.xyz;
    let kind = abs(surface.w);
    let own = select(1.0, -1.0, surface.w < 0.0);
    let d = in.pos.xy - view.at.xy - view.x.xy * base.x - view.y.xy * base.y - view.z.xy * base.z;
    if (kind == 1.0) {
        return vec4(base + vec3(solved(view.x.xy, view.y.xy, d), 0.0), own);
    }
    if (kind == 2.0) {
        return vec4(base + vec3(0.0, solved(view.y.xy, view.z.xy, d)), 2.0 * own);
    }
    if (kind == 3.0) {
        let along = solved(view.x.xy, view.z.xy, d);
        return vec4(base + vec3(along.x, 0.0, along.y), 3.0 * own);
    }
    if (kind == 4.0) {
        let up = solved(view.x.xy - view.y.xy, view.z.xy, d);
        let side = (4.0 + clamp(up.x + 0.5, 0.0, 0.96)) * own;
        if (up.y >= 0.0) {
            return vec4(base + vec3(up.x, -up.x, up.y), side);
        }
        return vec4(base + vec3(solved(view.x.xy, view.y.xy, d), 0.0), side);
    }
    return vec4(0.0);
}

@fragment
fn fs_glow(in: VsOut) -> @location(0) vec4<f32> {
    let shown = shaded(in);
    return vec4(shown.rgb * (1.0 - in.coverage), shown.a);
}

@vertex
fn vs_outline(@builtin(vertex_index) vi: u32, inst: Instance, @location(12) placement: vec4<f32>) -> PlacedOut {
    let q = placed(vi, inst);
    let at = q.local * placement.z + placement.xy;
    let shown = vec4(at.x / OUTLINES * 2.0 - 1.0, 1.0 - at.y / OUTLINES * 2.0, 0.0, 1.0);
    let pos = select(vec4(2.0, 2.0, 2.0, 1.0), shown, placement.w > 0.0);
    return PlacedOut(pos, q.t, q.uv_rect, q.color, q.add, q.local, q.clip, q.clip_mode, q.greyscale, q.chain, q.layer, q.coverage, placement);
}

const OUTLINES: f32 = 1024.0;

@fragment
fn fs_outline(in: VsOut, @location(11) @interpolate(flat) placement: vec4<f32>) -> @location(0) vec4<f32> {
    let shown = shaded(in);
    if (shown.a < 0.35) {
        discard;
    }
    if (placement.w == 1.0) {
        return vec4(1.0, 0.0, 0.0, 1.0);
    }
    let color = shown.rgb / shown.a;
    let is_glass = (color.b > 0.3 && color.b - color.r > 0.07) || shown.a < 0.9;
    return vec4(select(0.0, 1.0, is_glass), 1.0, 0.0, 1.0);
}
