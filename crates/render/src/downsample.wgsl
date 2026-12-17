@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    return vec4(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy)) * 2;
    let sum = textureLoad(source, p, 0) + textureLoad(source, p + vec2(1, 0), 0) + textureLoad(source, p + vec2(0, 1), 0)
        + textureLoad(source, p + vec2(1, 1), 0);
    return sum * 0.25;
}
