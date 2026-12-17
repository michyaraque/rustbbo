struct Globals {
    scale: vec2<f32>,
    offset: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var page: texture_2d<f32>;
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
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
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
    out.color = inst.color;
    out.add = inst.add.rgb;
    out.local = inst.origin + inst.axis_x * c.x + inst.axis_y * c.y;
    out.clip = inst.clip;
    let mode = round(inst.add.a * 255.0);
    out.greyscale = select(0.0, 1.0, mode >= 4.0);
    out.clip_mode = mode - out.greyscale * 4.0;
    return out;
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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (clipped(in)) {
        discard;
    }
    let size = vec2<f32>(textureDimensions(page));
    let half_texel = 0.5 / size;
    var f = fract(in.t);
    if (in.t.x >= 1.0 && f.x == 0.0) { f.x = 1.0; }
    if (in.t.y >= 1.0 && f.y == 0.0) { f.y = 1.0; }
    let uv = clamp(in.uv_rect.xy + f * in.uv_rect.zw, in.uv_rect.xy + half_texel, in.uv_rect.xy + in.uv_rect.zw - half_texel);
    var texel = textureSampleLevel(page, page_sampler, uv, 0.0);
    if (in.greyscale > 0.5) {
        texel = vec4(vec3(dot(texel.rgb, vec3(0.212671, 0.71516, 0.072169))), texel.a);
    }
    return vec4(min(texel.rgb * in.color.rgb + in.add * texel.a, vec3(texel.a)), texel.a) * in.color.a;
}

@fragment
fn fs_darken(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(page));
    let half_texel = 0.5 / size;
    let f = clamp(fract(in.t), vec2(0.0), vec2(1.0));
    let uv = clamp(in.uv_rect.xy + f * in.uv_rect.zw, in.uv_rect.xy + half_texel, in.uv_rect.xy + in.uv_rect.zw - half_texel);
    let texel = textureSampleLevel(page, page_sampler, uv, 0.0);
    let a = texel.a * in.color.a;
    let straight = select(vec3(1.0), texel.rgb / max(texel.a, 1e-5), texel.a > 0.0);
    return vec4(vec3(1.0) - a * (vec3(1.0) - straight * in.color.rgb), 1.0);
}
