struct Cell {
    foot: vec4<f32>,
    anchor: vec4<f32>,
    rect: vec4<f32>,
};

struct View {
    at: vec4<f32>,
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    ambient: vec4<f32>,
    tint: vec4<f32>,
    grade: vec4<f32>,
    size: vec4<f32>,
    outside: vec4<f32>,
    relief: vec4<f32>,
    levels: vec4<f32>,
    cells: array<Cell, 120>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var room: texture_2d<f32>;
@group(0) @binding(2) var place: texture_2d<f32>;
@group(0) @binding(3) var light: texture_2d<f32>;
@group(0) @binding(4) var glow: texture_2d<f32>;
@group(0) @binding(5) var near_halo: texture_2d<f32>;
@group(0) @binding(6) var far_halo: texture_2d<f32>;
@group(0) @binding(7) var linear: sampler;
@group(0) @binding(8) var ground: texture_2d<f32>;
@group(0) @binding(9) var outlines: texture_2d<f32>;

const HEIGHT: f32 = 0.8164966;
const SIDE: vec3<f32> = vec3(0.70710678, -0.70710678, 0.0);
const FRONT: vec3<f32> = vec3(0.70710678, 0.70710678, 0.0);
const SHADOW: f32 = 0.85;
const SLANT: f32 = 0.32;
const OUTLINES: f32 = 1024.0;
const STRIDE: f32 = 0.24;
const MOST_STEPS: i32 = 18;
const UNSEEN: f32 = 0.025;
const BESIDE: f32 = 0.4;
const CONTACT: f32 = 0.42;
const ALREADY_DRAWN: f32 = 0.6;
const KNEE: f32 = 1.0;
const MOST_LIGHT: f32 = 1.4;
const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

fn corner(vi: u32) -> vec2<f32> {
    return vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
}

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let c = corner(vi);
    return vec4(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0);
}

struct Lamp {
    @location(0) at: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) opening: vec4<f32>,
    @location(3) bounds: vec4<f32>,
    @location(4) near: vec4<u32>,
    @location(5) sectors_a: vec4<u32>,
    @location(6) sectors_b: vec4<u32>,
};

struct Lit {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) at: vec4<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) opening: vec4<f32>,
    @location(3) @interpolate(flat) bounds: vec4<f32>,
    @location(4) @interpolate(flat) near: vec4<u32>,
    @location(5) @interpolate(flat) sectors_a: vec4<u32>,
    @location(6) @interpolate(flat) sectors_b: vec4<u32>,
};

fn on_screen(p: vec3<f32>) -> vec2<f32> {
    return view.at.xy + view.x.xy * p.x + view.y.xy * p.y + view.z.xy * p.z;
}

fn beam_area(lamp: Lamp) -> vec4<f32> {
    let pane = floor(lamp.opening.z / 4.0);
    let inward = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), lamp.opening.z - pane * 4.0 == 1.0);
    let beam = (inward + inward.yxz * SLANT - vec3(0.0, 0.0, lamp.opening.w)) * lamp.at.w;
    let start = on_screen(lamp.at.xyz);
    let end = on_screen(lamp.at.xyz + beam);
    let side = view.x.xy * inward.y + view.y.xy * inward.x;
    let half = abs(side) * lamp.bounds.x + abs(view.z.xy) * lamp.bounds.y + vec2(2.0);
    return vec4(min(start, end) - half, max(start, end) + half);
}

@vertex
fn vs_lamp(@builtin(vertex_index) vi: u32, lamp: Lamp) -> Lit {
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0),
        vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
    );
    var area = vec4(on_screen(lamp.at.xyz), on_screen(lamp.at.xyz)) + vec4(-1.0, -1.0, 1.0, 1.0) * (lamp.bounds.x * view.at.z + 1.0);
    if (lamp.opening.z > 0.0) {
        area = beam_area(lamp);
    }
    let p = mix(area.xy, area.zw, corners[vi] * 0.5 + 0.5) / (ceil(view.size.xy / view.size.w) * view.size.w);
    var out: Lit;
    out.pos = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    out.at = lamp.at;
    out.color = lamp.color;
    out.opening = lamp.opening;
    out.bounds = lamp.bounds;
    out.near = lamp.near;
    out.sectors_a = lamp.sectors_a;
    out.sectors_b = lamp.sectors_b;
    return out;
}

fn ground_at(p: vec2<f32>) -> f32 {
    let uv = (p - view.relief.xy) * view.relief.zw;
    return view.levels.x + textureSampleLevel(ground, linear, uv, 0.0).r * view.levels.y;
}

fn solid_at(p: vec2<f32>) -> f32 {
    let uv = (p - view.relief.xy) * view.relief.zw;
    return view.levels.x + textureSampleLevel(ground, linear, uv, 0.0).g * view.levels.y;
}

fn shadowed(p: vec3<f32>, way: vec3<f32>, near: f32, tallest: f32) -> f32 {
    let far = length(way.xy);
    let last = far - 0.5;
    if (view.levels.z == 0.0 || last <= near || min(p.z, p.z + way.z) >= tallest) {
        return 0.0;
    }
    var hidden = 0.0;
    let steps = clamp(i32(ceil((last - near) / STRIDE)), 3, MOST_STEPS);
    for (var i = 0; i < steps; i++) {
        let along = mix(near, last, (f32(i) + 0.5) / f32(steps));
        let q = p + way * (along / far);
        if (q.z >= tallest) {
            if (way.z >= 0.0) {
                break;
            }
            continue;
        }
        let over = solid_at(q.xy) - q.z - 0.06;
        let softness = 0.16 + 0.22 * along;
        hidden = max(hidden, smoothstep(0.0, softness, over) * (1.0 - 0.55 * smoothstep(0.6, 4.5, along)));
        if (hidden > 0.98) {
            break;
        }
    }
    return hidden;
}

fn outlined(rect: vec4<f32>, at: vec2<f32>, spread: f32) -> vec2<f32> {
    var around = array<vec2<f32>, 9>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0),
        vec2(0.7, 0.7), vec2(-0.7, 0.7), vec2(0.7, -0.7), vec2(-0.7, -0.7),
    );
    var total = vec2(0.0);
    for (var i = 0; i < 9; i++) {
        let q = at + around[i] * spread;
        if (all(q > rect.xy) && all(q < rect.zw)) {
            total += textureSampleLevel(outlines, linear, q / OUTLINES, 0.0).rg;
        }
    }
    return total / 9.0;
}

fn behind(index: u32, p: vec4<f32>, way: vec3<f32>, far: f32, blur: f32, known: f32, is_beam: bool) -> f32 {
    let foot = view.cells[index - 1u].foot;
    let ahead = way.xy / far;
    let toward = foot.xy - p.xy;
    let away = dot(toward, ahead);
    if (away <= 0.0 || away >= far - 0.1) {
        return known;
    }
    let height = p.z + way.z * away / far - foot.z;
    let anchor = view.cells[index - 1u].anchor;
    if (height < -0.15 || anchor.z == 0.0) {
        return known;
    }
    let rect = view.cells[index - 1u].rect;
    let side = dot(toward, vec2(ahead.y, -ahead.x));
    let at = anchor.xy + vec2(side * 45.2548, -height * 32.0) * anchor.z;
    let spread = (0.7 + blur * away) * anchor.z;
    if (any(at < rect.xy - vec2(spread)) || any(at > rect.zw + vec2(spread))) {
        return known;
    }
    let itself = select(1.0, smoothstep(foot.w * 0.5, foot.w * 1.3, length(toward)), floor(abs(p.w)) == 4.0);
    let beside = select(smoothstep(foot.w, foot.w + BESIDE, distance(foot.xy, p.xy + way.xy)), 1.0, is_beam);
    let most = itself * beside * (1.0 - 0.45 * smoothstep(1.0, 6.0, away));
    if (most <= known) {
        return known;
    }
    return max(known, outlined(rect, at, spread).r * most);
}

fn turn_of(away: vec2<f32>) -> u32 {
    let slope = away.y / max(abs(away.x) + abs(away.y), 0.00001);
    return u32((1.0 + select(2.0 - slope, slope, away.x >= 0.0)) * 4.0) & 15u;
}

fn byte_of(packed: vec4<u32>, index: u32) -> u32 {
    return (packed[(index >> 2u) & 3u] >> ((index & 3u) * 8u)) & 255u;
}

fn screened(in: Lit, p: vec4<f32>, way: vec3<f32>, blur: f32, sector: u32, known: f32) -> f32 {
    let far = max(length(way.xy), 0.001);
    let pair = select(in.sectors_a, in.sectors_b, sector >= 8u)[(sector >> 1u) & 3u];
    var left = (pair >> ((sector & 1u) * 16u)) & 65535u;
    var hidden = known;
    while (left != 0u && hidden < 0.995) {
        let lowest = left & (~left + 1u);
        left ^= lowest;
        hidden = behind(byte_of(in.near, u32(log2(f32(lowest)) + 0.5)), p, way, far, blur, hidden, in.opening.z > 0.0);
    }
    return hidden;
}

fn enclosed(p: vec3<f32>) -> f32 {
    if (view.levels.z == 0.0) {
        return 0.0;
    }
    var sides = array<vec2<f32>, 8>(
        vec2(0.34, 0.0), vec2(-0.34, 0.0), vec2(0.0, 0.34), vec2(0.0, -0.34),
        vec2(0.5, 0.5), vec2(-0.5, 0.5), vec2(0.5, -0.5), vec2(-0.5, -0.5),
    );
    var total = 0.0;
    for (var i = 0; i < 8; i++) {
        total += smoothstep(0.05, 0.9, ground_at(p.xy + sides[i]) - p.z);
    }
    return total / 8.0;
}

fn beam(p: vec4<f32>, in: Lit) -> vec3<f32> {
    let pane = floor(in.opening.z / 4.0);
    let facing = in.opening.z - pane * 4.0;
    let inward = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), facing == 1.0);
    let along = inward.yxz;
    let offset = p.xyz - in.at.xyz;
    let depth = dot(offset, inward);
    if (depth < 0.08) {
        return vec3(0.0);
    }
    let slid = dot(offset, along) - SLANT * depth;
    let raised = offset.z + in.opening.w * depth;
    let across = abs(slid);
    let level = abs(raised);
    let edge = 0.04 + 0.035 * depth;
    var inside = (1.0 - smoothstep(in.opening.x - edge, in.opening.x + edge, across)) * (1.0 - smoothstep(in.opening.y - edge, in.opening.y + edge, level));
    if (pane > 0.0) {
        let cell = view.cells[u32(pane) - 1u];
        let at = cell.anchor.xy + vec2(select(slid, -slid, facing == 1.0), slid * 0.5 - raised) * 32.0 * cell.anchor.z;
        let glass = outlined(cell.rect, at, (0.5 + 0.55 * depth) * cell.anchor.z);
        inside = select(glass.r, inside * (1.0 - glass.r), cell.anchor.w == 1.0);
    }
    if (inside <= 0.0) {
        return vec3(0.0);
    }
    let kind = floor(abs(p.w));
    let way = (vec3(0.0, 0.0, in.opening.w) - inward - along * SLANT) * depth;
    let hidden = screened(in, p, way, 0.9, u32(clamp((slid / in.bounds.x + 1.0) * 8.0, 0.0, 15.0)), shadowed(p.xyz, way, select(0.2, 0.7, kind == 4.0), in.bounds.z - 0.06));
    let faded = 1.0 - smoothstep(0.55, 1.0, depth / in.at.w);
    return in.color.rgb * inside * faded * (1.0 - SHADOW * in.color.a * hidden);
}

@fragment
fn fs_lamp(in: Lit) -> @location(0) vec4<f32> {
    let p = textureLoad(place, vec2<i32>(in.pos.xy) * i32(view.size.w), 0);
    if (p.w == 0.0) {
        discard;
    }
    if (in.opening.z > 0.0) {
        return vec4(beam(p, in), 1.0);
    }
    let way = in.at.xyz - p.xyz;
    let toward = vec3(way.xy, way.z * HEIGHT);
    let distance = length(toward);
    if (distance >= in.at.w) {
        discard;
    }
    let side = abs(p.w);
    let kind = floor(side);
    var normal = vec3(0.0, 0.0, 1.0);
    var wrap = 0.55;
    if (kind == 2.0) {
        normal = vec3(1.0, 0.0, 0.0);
    } else if (kind == 3.0) {
        normal = vec3(0.0, 1.0, 0.0);
    } else if (kind == 4.0) {
        let turn = ((side - 4.0) * 2.0 - 1.0) * 1.1;
        normal = normalize(FRONT * cos(turn) + SIDE * sin(turn) + vec3(0.0, 0.0, 0.45));
        wrap = 0.7;
    }
    let lean = clamp((dot(normal, toward / max(distance, 0.05)) + wrap) / (1.0 + wrap), 0.0, 1.0);
    var facing = mix(1.0, lean, smoothstep(0.0, 0.7, distance));
    if (p.w < 0.0) {
        facing *= mix(0.2, 1.0, smoothstep(0.7, 1.7, distance));
    }
    let far = distance / in.at.w;
    let reach = 1.0 - far * far;
    let strength = reach * reach / (1.0 + 0.9 * distance * distance / in.at.w);
    var open = 1.0;
    let brightest = max(max(in.color.r, in.color.g), in.color.b) * strength * facing;
    if (brightest < UNSEEN * 0.3) {
        discard;
    }
    if (in.color.a > 0.0 && brightest > UNSEEN) {
        let sector = turn_of(-way.xy);
        var hidden = 0.0;
        if (((u32(in.bounds.w) >> sector) & 1u) == 1u) {
            hidden = shadowed(p.xyz, way, select(0.2, 0.8, kind == 4.0), in.bounds.z - 0.06);
        }
        open = 1.0 - SHADOW * in.color.a * screened(in, p, way, 3.0, sector, hidden);
    }
    return vec4(in.color.rgb * strength * facing * open, 1.0);
}

fn averaged(source: texture_2d<f32>, cell: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(source)) - vec2(1);
    var total = vec4(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            total += textureLoad(source, clamp(cell * 4 + vec2(x, y), vec2(0), last), 0);
        }
    }
    return total / 16.0;
}

@fragment
fn fs_shrink(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return averaged(glow, vec2<i32>(pos.xy));
}

fn spread(source: texture_2d<f32>, pos: vec2<f32>, step: vec2<i32>) -> vec4<f32> {
    var weights = array<f32, 5>(0.2270270, 0.1945946, 0.1216216, 0.0540541, 0.0162162);
    let last = vec2<i32>(textureDimensions(source)) - vec2(1);
    let p = vec2<i32>(pos);
    var total = textureLoad(source, p, 0) * weights[0];
    for (var i = 1; i < 5; i++) {
        total += textureLoad(source, clamp(p + step * i, vec2(0), last), 0) * weights[i];
        total += textureLoad(source, clamp(p - step * i, vec2(0), last), 0) * weights[i];
    }
    return total;
}

@fragment
fn fs_across(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return spread(glow, pos.xy, vec2(1, 0));
}

@fragment
fn fs_down(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return spread(glow, pos.xy, vec2(0, 1));
}

fn received_at(pixel: vec2<i32>, p: vec4<f32>) -> vec3<f32> {
    let step = i32(view.size.w);
    let cell = pixel / step;
    let within = vec2<f32>(pixel - cell * step) / view.size.w;
    if (all(within == vec2(0.0))) {
        return textureLoad(light, cell, 0).rgb;
    }
    let last = vec2<i32>(textureDimensions(light)) - vec2(1);
    var total = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let side = vec2(i & 1, i >> 1u);
        let near = select(vec2(1.0) - within, within, side == vec2(1));
        let share = near.x * near.y;
        if (share == 0.0) {
            continue;
        }
        let at = min(cell + side, last);
        let q = textureLoad(place, at * step, 0);
        let likeness = select(0.0001, 1.0, sign(p.w) * floor(abs(p.w)) == sign(q.w) * floor(abs(q.w)));
        let apart = distance(p.xyz, q.xyz) * view.at.z / view.size.w;
        total += vec4(textureLoad(light, at, 0).rgb, 1.0) * share * likeness / (0.5 + apart * apart * apart);
    }
    return total.rgb / total.a;
}

fn exposed(amount: vec3<f32>) -> vec3<f32> {
    let strongest = max(max(amount.r, amount.g), max(amount.b, 0.001));
    let over = max(strongest - KNEE, 0.0);
    let kept = min(strongest, KNEE) + (MOST_LIGHT - KNEE) * over / (over + 1.0);
    return amount * kept / strongest;
}

fn burning(shown: vec3<f32>, own: vec3<f32>) -> f32 {
    let level = max(max(shown.r, shown.g), shown.b);
    let richness = 1.0 - min(min(shown.r, shown.g), shown.b) / max(level, 0.001);
    let vivid = smoothstep(0.5, 0.9, level) * smoothstep(0.25, 0.7, richness);
    let covered = smoothstep(0.03, 0.3, max(max(own.r, own.g), own.b));
    return max(vivid, covered) * 1.1;
}

fn rolled(color: vec3<f32>) -> vec3<f32> {
    let over = max(color - vec3(0.8), vec3(0.0));
    return min(color, vec3(0.8)) + 0.2 * over / (over + 0.2);
}

fn grain(p: vec2<i32>) -> f32 {
    var pattern = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return pattern[(p.y & 3) * 4 + (p.x & 3)] / 16.0 - 0.46875;
}

@fragment
fn fs_show(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(floor(pos.xy / view.size.z));
    let shown = textureLoad(room, vec2<i32>(pos.xy), 0).rgb;
    let p = textureLoad(place, min(pixel, vec2<i32>(textureDimensions(place)) - vec2(1)), 0);
    var color = shown * view.outside.rgb;
    if (p.w != 0.0) {
        let own = textureLoad(glow, pixel, 0).rgb;
        let drawn = smoothstep(0.03, 0.4, max(max(own.r, own.g), own.b));
        let received = received_at(pixel, p) * (1.0 - ALREADY_DRAWN * drawn);
        var ambient = view.ambient.rgb;
        if (abs(p.w) < 4.0) {
            ambient *= 1.0 - CONTACT * view.at.w * enclosed(p.xyz);
        }
        var amount = exposed(ambient + received);
        if (p.w < 0.0) {
            amount = max(amount, vec3(burning(shown, own)));
        }
        let lifted = clamp((max(max(amount.r, amount.g), amount.b) - 1.0) * 4.0, 0.0, 1.0);
        color = mix(shown * amount, rolled(shown * amount), lifted) + own * max(vec3(1.0) - amount, vec3(0.0)) + received * 0.018;
    }
    let uv = (vec2<f32>(pixel) + vec2(0.5)) / view.size.xy;
    let halo = textureSampleLevel(near_halo, linear, uv, 0.0).rgb * 0.55 + textureSampleLevel(far_halo, linear, uv, 0.0).rgb * 0.9;
    color += halo * view.ambient.w * (vec3(1.0) - clamp(color, vec3(0.0), vec3(1.0)) * 0.6);
    color = (color - vec3(0.5)) * view.grade.y + vec3(0.5);
    color = mix(vec3(dot(color, LUMA)), color, view.grade.z) * view.grade.x * view.tint.rgb;
    let edge = length((uv - vec2(0.5)) * vec2(1.0, 0.85)) * 1.6;
    color *= 1.0 - view.grade.w * smoothstep(0.55, 1.35, edge);
    let is_graded = view.tint.w;
    return vec4(color + vec3(grain(pixel) * is_graded * 0.9 / 255.0), 1.0);
}
