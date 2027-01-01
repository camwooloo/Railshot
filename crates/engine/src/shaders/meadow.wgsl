// Grass that grows by itself on every surface of the material grass. Joined to `common.wgsl` and `scene.wgsl`.
// A map from above knows where grass is, how high the ground lies there and what lies on it. Blades are worked out from the number of
// their patch alone, so nothing is stored for them, and they are lit once per corner instead of once per pixel.

struct Meadow {
    at: vec4<f32>,       // middle of the map: x and z, half its width, height of its top
    look: vec4<f32>,     // height of the blades, how many at most in a patch, how far they grow, height that the map covers
    tip: vec4<f32>,      // colour of the tips, w: metres that a pixel covers one metre away
    more: vec4<f32>,     // width of a patch, share of flowers
    pushers: array<vec4<f32>, 8>, // who stands in it: feet, w: how wide, 0 for nobody
};
@group(3) @binding(0) var<uniform> meadow: Meadow;
@group(3) @binding(1) var<storage, read> patches: array<vec4<f32>>;
@group(3) @binding(2) var ground_color: texture_2d<f32>; // w: 1 where grass grows
@group(3) @binding(3) var ground_depth: texture_depth_2d;
@group(1) @binding(0) var grass_depth: texture_depth_2d;

const GRASS: u32 = 15u;
/// The even colour of the material where nobody has chosen another.
const GREEN: vec3<f32> = vec3<f32>(0.095, 0.140, 0.030);

struct G { @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32>, @location(1) world: vec3<f32>, @location(2) @interpolate(flat) mat: u32, @location(3) @interpolate(flat) color: u32 };
@vertex fn vs_ground(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(4) part: u32) -> G {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    var g: G;
    g.world = o.pos.xyz + rotate(o.rot, pos * s);
    g.clip = eye.view_proj * vec4(g.world, 1.0);
    g.normal = rotate(o.rot, normalize(normal / s));
    g.mat = select(o.tag.x, (part >> 24u) & 15u, part != 0u);
    g.color = select(part, o.tag.w, part == 0u || o.tag.w != 0u);
    return g;
}
/// Where grass grows. Too steep a slope stays bare.
@fragment fn fs_ground(g: G) -> @location(0) vec4<f32> {
    if (g.mat != GRASS || normalize(g.normal).y < 0.62) { discard; }
    return vec4(select(GREEN, unpack(g.color), g.color != 0u), 1.0);
}
/// Paths, floors and stones that lie on the ground keep it free.
@fragment fn fs_cover(g: G) -> @location(0) vec4<f32> {
    let z = textureLoad(grass_depth, vec2<i32>(g.clip.xy), 0);
    let above = (z - g.clip.z) * eye.cam.w;
    if (g.mat == GRASS || z >= 1.0 || above < -0.03 || above > 0.45) { discard; }
    return vec4(0.0);
}

fn chance(n: vec2<u32>) -> vec4<f32> {
    var v = vec4(n.x, n.y, n.x ^ 0x9e3779b9u, n.y * 31u + 7u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v ^= v >> vec4(16u);
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return vec4<f32>(v >> vec4(8u)) / 16777216.0;
}
fn ground_at(t: vec2<i32>) -> f32 { return meadow.at.w - textureLoad(ground_depth, t, 0) * meadow.look.w; }

struct B { @builtin(position) clip: vec4<f32>, @location(0) color: vec3<f32>, @location(1) world: vec3<f32> };
fn nowhere() -> B { return B(vec4(2.0, 2.0, 2.0, 1.0), vec3(0.0), vec3(0.0)); }

@vertex fn vs_blade(@builtin(vertex_index) corner: u32, @builtin(instance_index) which: u32) -> B {
    let most = u32(meadow.look.y);
    let own = patches[which / most];
    let k = which % most;
    let place = vec2<i32>(round(own.xy / meadow.more.x));
    let r = chance(vec2(bitcast<u32>(place.x * 7919 + place.y * 104729), k));
    let xz = own.xy + r.xy * meadow.more.x;

    let wide_map = vec2<f32>(textureDimensions(ground_color));
    let on_map = (xz - meadow.at.xy + meadow.at.z) / (2.0 * meadow.at.z) * wide_map;
    let t = vec2<i32>(floor(on_map));
    if (any(t < vec2(1)) || any(t >= vec2<i32>(wide_map) - 2)) { return nowhere(); }
    let ground = textureLoad(ground_color, t, 0);
    if (ground.w < 0.5) { return nowhere(); }
    // Where earth shows only single, low blades are left.
    var thick = 1.0;
    var tall = r.z;
    if (frame.fire.w > 0.0) {
        thick = grass_cover(xz);
        if (r.z * 0.96 + 0.02 > thick) { return nowhere(); }
        // Those that are left are not all short ones.
        tall = mix(fract(r.z * 61.3 + r.w), 1.0, 0.30 * frame.air.y);
    }
    // The height between the dots of the map, so that slopes have no steps.
    let here = ground_at(t);
    let h1 = ground_at(t + vec2(1, 0)); let h2 = ground_at(t + vec2(0, 1));
    let dx = clamp(h1 - here, -0.3, 0.3); let dz = clamp(h2 - here, -0.3, 0.3);
    let f = fract(on_map) - 0.5;
    let root = vec3(xz.x, here + dx * f.x + dz * f.y - 0.01, xz.y);
    let dot_wide = 2.0 * meadow.at.z / wide_map.x;
    let up = normalize(vec3(-dx, dot_wide, -dz));

    // Fewer and broader blades further away. Each shrinks before it goes, so none ever pops.
    let to_eye = eye.cam.xyz - root;
    let dist = length(to_eye);
    let far = meadow.look.z;
    let keep = min(pow(7.0 / max(dist, 7.0), 1.45), 1.0) * smoothstep(far, far * 0.75, dist);
    let turn_no = f32(k) / f32(most);
    if (turn_no >= keep) { return nowhere(); }
    let grown = saturate((keep - turn_no) / (0.25 * keep));

    // Blades stand in tufts that share a height and a way to lean.
    let tuft = noise2(xz * 1.9 + 40.0);
    let field = noise2(xz * 0.13) * 0.6 + noise2(xz * 0.41 + 17.0) * 0.4;
    var high = meadow.look.x * (0.45 + 0.55 * tall) * (0.55 + 0.9 * tuft) * (0.70 + 0.6 * field) * grown * (0.70 + 0.30 * thick);
    let fine = frame.air.y;
    high *= 1.0 + fine * (1.1 * smoothstep(0.88, 1.0, tall) - 0.12);
    let a = 6.2832 * (noise2(xz * 1.1 + 90.0) * 1.7 + r.w * 0.45);
    let lean = vec2(cos(a), sin(a));
    var bend = lean * (0.30 + 0.45 * r.w);

    // Gusts run over the field as broad waves.
    let time = eye.cam.w;
    let wind = normalize(vec2(0.86, 0.50));
    let gust = noise2(xz * 0.085 - wind * time * 0.55) * 0.7 + noise2(xz * 0.31 - wind * time * 1.1) * 0.3;
    bend += wind * (0.75 * gust * gust + 0.07 * sin(time * 2.6 + r.z * 6.3 + xz.x * 0.7));
    var flat_down = 0.0;
    for (var i = 0; i < 8; i++) {
        let p = meadow.pushers[i];
        if (p.w <= 0.0) { continue; }
        let away = xz - p.xz;
        let d = length(away);
        if (d < p.w && abs(root.y - p.y) < 1.0) {
            let push = 1.0 - d / p.w;
            bend += away / max(d, 0.02) * push * 1.5;
            flat_down = max(flat_down, push);
        }
    }
    high *= 1.0 - 0.55 * flat_down;

    let flower = r.w * 7.0 % 1.0 < meadow.more.y * 0.10 * smoothstep(0.45, 0.7, field) && dist < far * 0.6;
    let step = corner >> 1u;
    var along = f32(step) / 3.0;
    // A flower is a thin stem with a small head at its end.
    if (flower) { along = array<f32, 4>(0.0, 0.88, 0.95, 1.0)[step]; high *= 1.12; }
    let side = select(-1.0, 1.0, (corner & 1u) == 1u) * select(1.0, 0.0, corner == 6u);
    // A bow: the root stands upright, the tip gives way.
    let drop = min(dot(bend, bend) * 0.30, 0.45);
    let spine = up * high * (along - drop * along * along) + vec3(bend.x, 0.0, bend.y) * high * along * along;
    let toward = to_eye / dist;
    let across_flat = normalize(vec2(-lean.y, lean.x) * 0.6 + normalize(vec2(toward.z, -toward.x) + 1e-5) * select(-0.8, 0.8, dot(vec2(-lean.y, lean.x), vec2(toward.z, -toward.x)) > 0.0));
    var wide = (0.0055 + 0.0060 * tall) * (1.0 - 0.38 * fine) * (0.7 + 0.6 * tuft) * min(pow(keep, -0.62), 7.0);
    wide = max(wide, dist * meadow.tip.w * 0.55) * (1.0 - pow(along, 1.6) * 0.85);
    if (flower) { wide = select(max(0.0022, dist * meadow.tip.w * 0.4), 0.017 + dist * 0.0005, step == 2u); }
    let world = root + spine + vec3(across_flat.x, 0.0, across_flat.y) * side * wide;

    // Colour: dark at the root, lighter and drier to the tip, with broad patches of different growth.
    var base = ground.rgb;
    base = mix(base, base * vec3(1.45, 1.12, 0.62), smoothstep(0.40, 0.75, field) * 0.75);
    base = mix(base, base * vec3(0.66, 0.84, 0.90), smoothstep(0.42, 0.18, field) * 0.6);
    var color = mix(base * mix(mix(0.42, 0.66, fine), 0.80, tall), meadow.tip.rgb * mix(0.75, 1.15, r.w), pow(along, 1.4) * 0.72);
    if (flower && step >= 2u) { color = select(select(vec3(0.90, 0.88, 0.80), vec3(0.92, 0.62, 0.10), r.x > 0.45), vec3(0.45, 0.28, 0.75), r.x > 0.8); }
    // Single blades on bare earth have light all around them, down to the root.
    let alone = saturate(fine * (1.25 - thick));
    color = mix(color, ground.rgb * mix(0.85, 1.1, r.w), alone * 0.65 * (1.0 - along));
    let shade = mix(mix(0.34, 0.86, alone), 1.0, smoothstep(0.0, 0.7, along + 0.25 * saturate(dist / 25.0)));

    // Light from the ground's side of things: a field is lit as one soft surface, not as thousands of needles.
    let round = normalize(up * 1.5 + vec3(lean.x, 0.2, lean.y) * 0.45 + vec3(bend.x, 0.0, bend.y) * along * 0.5);
    var light = (bounced(root + up * 0.25, up, vec3(0.0)) * frame.effects.y + frame.ambient.rgb) * 1.05;
    if (frame.sun_dir.w > 0.5) {
        let l = frame.sun_dir.xyz;
        let clear = sun_shadow(root + up * (0.10 + high * along * 0.8), up, vec2(0.5));
        let through = pow(saturate(-dot(toward, l)), 4.0) * along * 0.45;
        light += frame.sun_color.rgb / PI * clear * (saturate(dot(round, l) * 0.85 + 0.15) + through) * (0.85 + 0.55 * gust * along);
    }
    var left = lamps_near(root);
    while (left != 0u) {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let l = frame.lights[i];
        let d = l.pos_range.xyz - (root + up * high * along);
        let dist2 = dot(d, d);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let q = dist2 / range2;
        let window = saturate(1.0 - q * q);
        let dir = d * inverseSqrt(dist2);
        var power = window * window / (dist2 + 0.25);
        if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        light += l.color_kind.rgb * power / PI * saturate(dot(round, dir) * 0.6 + 0.4);
    }
    return B(eye.view_proj * vec4(world, 1.0), color * light * shade, world);
}
@fragment fn fs_blade(b: B) -> @location(0) vec4<f32> {
    let to_cam = eye.cam.xyz - b.world;
    let dist = length(to_cam);
    return vec4(air(b.color, b.world, to_cam / dist, dist, b.clip.xy), 1.0);
}
