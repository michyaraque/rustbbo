struct Pass {
    a: vec4<f32>,
    b: vec4<f32>,
}

@group(0) @binding(0) var<uniform> data: Pass;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var aux: texture_2d<f32>;
@group(0) @binding(3) var linear: sampler;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

fn load(p: vec2<i32>) -> vec4<f32> {
    let hi = vec2<i32>(textureDimensions(source)) - vec2(1);
    return textureLoad(source, clamp(p, vec2(0), hi), 0);
}

@fragment
fn fs_shrink(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let factor = i32(data.a.x);
    let origin = vec2<i32>(floor(pos.xy)) * factor;
    var total = vec4<f32>(0.0);
    for (var y = 0; y < factor; y++) {
        for (var x = 0; x < factor; x++) {
            total += load(origin + vec2(x, y));
        }
    }
    return total / f32(factor * factor);
}

@fragment
fn fs_blur(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let step = vec2<i32>(data.a.xy);
    let extent = i32(ceil((data.a.z - 1.0) * 0.5));
    var total = vec4<f32>(0.0);
    for (var offset = -extent; offset <= extent; offset++) {
        total += load(p + step * offset) * select(data.a.w, 1.0, abs(offset) < extent);
    }
    return floor(total * (255.0 / data.a.z) + 0.00001) / 255.0;
}

@fragment
fn fs_mix(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / (data.a.x * vec2<f32>(textureDimensions(aux)));
    return mix(load(vec2<i32>(floor(pos.xy))), textureSampleLevel(aux, linear, uv, 0.0), data.a.y);
}

fn falloff(distance: f32, inner: f32) -> f32 {
    if (inner >= 254.0) {
        return select(1.0, 0.0, distance < 1.0);
    }
    let t = clamp((distance * 255.0 - inner) / (255.0 - inner), 0.0, 1.0);
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

@fragment
fn fs_darkness(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    var darkness = 1.0;
    if (data.a.z > 0.0 && data.a.w > 0.0) {
        darkness = falloff(length((pos.xy - data.a.xy) / data.a.zw), data.b.x);
    }
    let light = load(vec2<i32>(floor(pos.xy))).r;
    return vec4(0.0, 0.0, 0.0, min(darkness, 1.0 - light) * data.b.y);
}
