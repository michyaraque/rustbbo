struct Pass {
    blur: vec4<f32>,
    size: vec4<f32>,
    color: vec4<f32>,
    glow: vec4<f32>,
};

@group(0) @binding(0) var<uniform> pass_data: Pass;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var aux: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

fn load(t: texture_2d<f32>, p: vec2<i32>) -> vec4<f32> {
    let hi = vec2<i32>(pass_data.size.xy) - vec2(1);
    return textureLoad(t, clamp(p, vec2(0), hi), 0);
}

@fragment
fn fs_blur(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let step = vec2<i32>(pass_data.blur.xy);
    let extent = i32(ceil((pass_data.blur.z - 1.0) * 0.5));
    let middle = extent - 1;
    var total = vec4<f32>(0.0);
    for (var offset = -extent; offset <= extent; offset++) {
        let weight = select(pass_data.blur.w, 1.0, abs(offset) <= middle);
        total += load(source, p + step * offset) * weight;
    }
    return floor(total * (255.0 / pass_data.blur.z) + 0.00001) / 255.0;
}

@fragment
fn fs_glow(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let src = load(source, p);
    let blurred = load(aux, p).a;
    let inner = pass_data.glow.y > 0.5;
    let knockout = pass_data.glow.z > 0.5;
    let glow_alpha = pass_data.color.a * clamp(select(blurred, 1.0 - blurred, inner) * pass_data.glow.x, 0.0, 1.0);
    let glow = vec4(pass_data.color.rgb, 1.0) * glow_alpha;
    var result: vec4<f32>;
    if (inner) {
        result = glow * src.a;
        if (!knockout) {
            result += src * (1.0 - glow_alpha);
        }
    } else {
        result = glow * (1.0 - src.a);
        if (!knockout) {
            result += src;
        }
    }
    return result;
}

@fragment
fn fs_half(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy)) * 2;
    let sum = load(source, p) + load(source, p + vec2(1, 0)) + load(source, p + vec2(0, 1)) + load(source, p + vec2(1, 1));
    return round(sum * (255.0 / 4.0)) / 255.0;
}

@fragment
fn fs_mask(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let plane = load(source, p);
    let mask = load(aux, p);
    if (plane.a <= 0.0) {
        return vec4(0.0);
    }
    let alpha = mix(plane.a, min(mask.r, plane.a), mask.a);
    return vec4(plane.rgb * (alpha / plane.a), alpha);
}

const REACH: i32 = 14;
const SHADOW_REACH: i32 = 3;
const LIGHT: vec3<f32> = vec3(-0.5, -0.4, 0.77);

struct Garment {
    order: f32,
    is_shaped: bool,
};

fn garment(p: vec2<i32>) -> Garment {
    if (any(p < vec2(0)) || any(p >= vec2<i32>(pass_data.size.xy))) {
        return Garment(0.0, false);
    }
    let label = textureLoad(aux, p, 0);
    return Garment(round(label.r * 255.0), label.g > 0.5);
}

fn reach(p: vec2<i32>, step: vec2<i32>, order: f32) -> f32 {
    for (var i = 1; i <= REACH; i++) {
        if (garment(p + step * i).order != order) {
            return f32(i) - 0.5;
        }
    }
    return f32(REACH);
}

fn slope(p: vec2<i32>, step: vec2<i32>, order: f32) -> f32 {
    let before = reach(p, -step, order);
    let after = reach(p, step, order);
    return (before - after) / (before + after);
}

@fragment
fn fs_volume(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let plain = load(source, p);
    let own = garment(p);
    if (!own.is_shaped || plain.a <= 0.0) {
        return plain;
    }
    let across = slope(p, vec2(1, 0), own.order) * 0.85;
    let down = slope(p, vec2(0, 1), own.order) * 0.45;
    let normal = vec3(across, down, sqrt(max(1.0 - across * across - down * down, 0.0)));
    let light = (dot(normal, LIGHT) - 0.62) * 0.75;
    var shadow = 0.0;
    for (var i = 1; i <= SHADOW_REACH; i++) {
        let fading = 1.0 - f32(i - 1) / f32(SHADOW_REACH);
        if (garment(p - vec2(0, i)).order > own.order) {
            shadow = max(shadow, fading);
        }
        if (garment(p - vec2(i, 0)).order > own.order) {
            shadow = max(shadow, fading * 0.8);
        }
    }
    let shade = max(1.0 + light - shadow * 0.32, 0.0);
    let brightest = max(max(plain.r, plain.g), max(plain.b, 0.001));
    return vec4(plain.rgb * min(shade, plain.a / brightest), plain.a);
}
