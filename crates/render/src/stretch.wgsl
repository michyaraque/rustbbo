struct Stretch {
    factor: f32,
    pad: vec3<f32>,
};

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<uniform> stretch: Stretch;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_stretch(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let end = pos.xy / stretch.factor + 0.5 / stretch.factor;
    let edge = floor(end);
    let share = clamp((end - edge) * stretch.factor, vec2(0.0), vec2(1.0));
    let last = vec2<i32>(textureDimensions(picture)) - 1;
    let far = clamp(vec2<i32>(edge), vec2(0), last);
    let near = clamp(vec2<i32>(edge) - 1, vec2(0), last);
    let above = mix(textureLoad(picture, near, 0), textureLoad(picture, vec2(far.x, near.y), 0), share.x);
    let below = mix(textureLoad(picture, vec2(near.x, far.y), 0), textureLoad(picture, far, 0), share.x);
    return mix(above, below, share.y);
}
