struct Globals {
    scale: vec2<f32>,
    offset: vec2<f32>,
};

struct Matrix {
    r: vec4<f32>,
    g: vec4<f32>,
    b: vec4<f32>,
    a: vec4<f32>,
    offset: vec4<f32>,
};

struct Chain {
    flags: vec4<f32>,
    before: Matrix,
    glow_color: vec4<f32>,
    blur: vec4<f32>,
    after: array<Matrix, 4>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> chains: array<Chain, 16>;
@group(1) @binding(0) var page: texture_2d_array<f32>;
@group(1) @binding(1) var page_sampler: sampler;

struct Instance {
    @location(0) origin: vec2<f32>,
    @location(1) axis_x: vec2<f32>,
    @location(2) axis_y: vec2<f32>,
    @location(3) uv_rect: vec4<f32>,
    @location(4) uv_repeat: vec2<f32>,
    @location(5) color: vec4<f32>,
    @location(6) uv_offset: vec2<f32>,
    @location(7) add: vec4<f32>,
    @location(8) clip: vec4<f32>,
    @location(9) chain: u32,
    @location(10) layer: u32,
    @location(11) opacity: f32,
};

struct VsOut {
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
};

fn placed(vi: u32, inst: Instance) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let c = corners[vi];
    let p = inst.origin + inst.axis_x * c.x + inst.axis_y * c.y + globals.offset;
    var out: VsOut;
    out.pos = vec4(p.x * globals.scale.x - 1.0, 1.0 - p.y * globals.scale.y, 0.0, 1.0);
    var t = c * abs(inst.uv_repeat);
    if (inst.uv_repeat.x < 0.0) {
        t.x = abs(inst.uv_repeat.x) - t.x;
    }
    if (inst.uv_repeat.y < 0.0) {
        t.y = abs(inst.uv_repeat.y) - t.y;
    }
    out.t = t + inst.uv_offset;
    out.uv_rect = inst.uv_rect;
    out.color = vec4(inst.color.rgb, inst.color.a * inst.opacity);
    out.add = inst.add.rgb;
    out.local = inst.origin + inst.axis_x * c.x + inst.axis_y * c.y;
    out.clip = inst.clip;
    let flags = round(inst.add.a * 255.0);
    out.coverage = select(1.0, 0.0, flags >= 8.0);
    let mode = flags - (1.0 - out.coverage) * 8.0;
    out.greyscale = select(0.0, 1.0, mode >= 4.0);
    out.clip_mode = mode - out.greyscale * 4.0;
    out.chain = inst.chain;
    out.layer = inst.layer;
    return out;
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    return placed(vi, inst);
}

fn clipped(in: VsOut) -> bool {
    if (in.clip_mode == 1.0) {
        return any(in.local < in.clip.xy) || any(in.local >= in.clip.zw);
    }
    if (in.clip_mode == 2.0) {
        let q = floor(in.local) - in.clip.xy;
        return dot(q, q) > in.clip.z * in.clip.z;
    }
    return false;
}

fn shaded(in: VsOut) -> vec4<f32> {
    if (clipped(in)) {
        discard;
    }
    let shown = painted(in);
    return vec4(shown.rgb, shown.a * in.coverage);
}

fn painted(in: VsOut) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(page));
    let half_texel = 0.5 / size;
    var f = fract(in.t);
    if (in.t.x >= 1.0 && f.x == 0.0) { f.x = 1.0; }
    if (in.t.y >= 1.0 && f.y == 0.0) { f.y = 1.0; }
    let uv = clamp(in.uv_rect.xy + f * in.uv_rect.zw, in.uv_rect.xy + half_texel, in.uv_rect.xy + in.uv_rect.zw - half_texel);
    if (in.chain > 0u) {
        return filtered(in, uv, size);
    }
    var texel = textureSampleLevel(page, page_sampler, uv, in.layer, 0.0);
    if (in.greyscale > 0.5) {
        texel = vec4(vec3(dot(texel.rgb, vec3(0.212671, 0.71516, 0.072169))), texel.a);
    }
    return vec4(min(texel.rgb * in.color.rgb + in.add * texel.a, vec3(texel.a)), texel.a) * in.color.a;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return shaded(in);
}

@fragment
fn fs_brightness(in: VsOut) -> @location(0) vec4<f32> {
    let color = shaded(in).rgb;
    return vec4(color, max(max(color.r, color.g), color.b));
}

@fragment
fn fs_darken(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(page));
    let half_texel = 0.5 / size;
    let f = clamp(fract(in.t), vec2(0.0), vec2(1.0));
    let uv = clamp(in.uv_rect.xy + f * in.uv_rect.zw, in.uv_rect.xy + half_texel, in.uv_rect.xy + in.uv_rect.zw - half_texel);
    let texel = textureSampleLevel(page, page_sampler, uv, in.layer, 0.0);
    let a = texel.a * in.color.a;
    let straight = select(vec3(1.0), texel.rgb / max(texel.a, 1e-5), texel.a > 0.0);
    return vec4(vec3(1.0) - a * (vec3(1.0) - straight * in.color.rgb), 1.0);
}

fn q8(c: vec4<f32>) -> vec4<f32> {
    return round(clamp(c, vec4(0.0), vec4(1.0)) * 255.0) / 255.0;
}

fn apply_matrix(c: vec4<f32>, m: Matrix) -> vec4<f32> {
    var s = c;
    if (s.a > 0.0) {
        s = vec4(s.rgb / s.a, s.a);
    }
    let r = vec4(dot(m.r, s), dot(m.g, s), dot(m.b, s), dot(m.a, s)) + m.offset;
    return q8(vec4(r.rgb * r.a, r.a));
}

struct Source {
    lo: vec2<i32>,
    hi: vec2<i32>,
    tint: vec4<f32>,
    layer: u32,
};

fn stage_input(src: Source, p: vec2<i32>, f: Chain) -> vec4<f32> {
    if (any(p < src.lo) || any(p >= src.hi)) {
        return vec4(0.0);
    }
    var c = q8(textureLoad(page, p, src.layer, 0) * vec4(src.tint.rgb * src.tint.a, src.tint.a));
    if (f.flags.x > 0.5) {
        c = apply_matrix(c, f.before);
    }
    if (f.flags.y > 0.5 && src.tint.a < 1.0) {
        c = q8(c / max(src.tint.a, 0.000001));
    }
    return c;
}

fn blur_extent(size: f32) -> i32 {
    if (size <= 1.0) {
        return 0;
    }
    return i32(ceil((size - 1.0) * 0.5));
}

fn blurred_alpha(src: Source, p: vec2<i32>, f: Chain) -> f32 {
    let ex = blur_extent(f.blur.x);
    let ey = blur_extent(f.blur.y);
    var column = 0.0;
    for (var dy = -ey; dy <= ey; dy++) {
        var row = 0.0;
        for (var dx = -ex; dx <= ex; dx++) {
            let w = select(f.blur.z, 1.0, abs(dx) <= ex - 1);
            row += stage_input(src, p + vec2(dx, dy), f).a * w;
        }
        if (ex > 0) {
            row = floor(row * (255.0 / f.blur.x) + 0.00001) / 255.0;
        }
        column += row * select(f.blur.w, 1.0, abs(dy) <= ey - 1);
    }
    if (ey > 0) {
        column = floor(column * (255.0 / f.blur.y) + 0.00001) / 255.0;
    }
    return column;
}

fn filtered(in: VsOut, uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let f = chains[in.chain - 1u];
    let p = vec2<i32>(floor(uv * size));
    let origin = vec2<i32>(round(in.uv_rect.xy * size));
    let src = Source(origin, origin + vec2<i32>(round(in.uv_rect.zw * size)), in.color, in.layer);
    var c = stage_input(src, p, f);
    if (f.flags.y > 0.5) {
        let glow_alpha = f.glow_color.a * clamp((1.0 - blurred_alpha(src, p, f)) * f.flags.w, 0.0, 1.0);
        let glow = vec4(f.glow_color.rgb, 1.0) * glow_alpha;
        c = q8((glow * c.a + c * (1.0 - glow_alpha)) * in.color.a);
    }
    for (var i = 0; i < i32(f.flags.z); i++) {
        c = apply_matrix(c, f.after[i]);
    }
    return c;
}

@fragment
fn fs_silhouette(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(page));
    let half_texel = 0.5 / size;
    var f = fract(in.t);
    if (in.t.x >= 1.0 && f.x == 0.0) { f.x = 1.0; }
    if (in.t.y >= 1.0 && f.y == 0.0) { f.y = 1.0; }
    let uv = clamp(in.uv_rect.xy + f * in.uv_rect.zw, in.uv_rect.xy + half_texel, in.uv_rect.xy + in.uv_rect.zw - half_texel);
    if (textureSampleLevel(page, page_sampler, uv, in.layer, 0.0).a <= 0.0) {
        discard;
    }
    return vec4(1.0);
}
