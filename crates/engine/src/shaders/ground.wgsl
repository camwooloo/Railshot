// Land. Joined to `common.wgsl` and `scene.wgsl`, whose light it uses. The part between the two marks in `fs` there is replaced by `SURFACE`
// below, so that scenes without land don't have a single line of this in their shaders.

const FAR = 6000.0;

struct Ground {
    place: vec4<f32>,   // lowest corner x and z, width in metres, points along one side
    bare: vec4<f32>,    // how much ground has to face up before rock begins to show, and where there is nothing else
    kinds: array<vec4<f32>, 5>, // x: material, y: 1 when it is recoloured
    colors: array<vec4<f32>, 5>,
};
@group(3) @binding(5) var<uniform> ground: Ground;
@group(3) @binding(6) var ground_paint: texture_2d<f32>;  // how much there is of layers 1 to 4
@group(3) @binding(7) var ground_slope: texture_2d<f32>;  // x and z of its direction
@group(3) @binding(8) var ground_samp: sampler;

/// One corner: its height, which column and row it is in, and whether it hangs below the edge to hide gaps.
fn land_at(h: f32, at: u32, tile: vec4<f32>) -> vec3<f32> {
    let end = ground.place.xy + ground.place.z;
    var xz = min(tile.xy + vec2(f32(at & 255u), f32((at >> 8u) & 255u)) * tile.z, end);
    // The last row runs on to the horizon, or wide land would end like a table.
    if (at >= 0x20000u) { return vec3(xz.x + sign(xz.x) * select(0.0, FAR, abs(xz.x) >= end.x - 0.01), h, xz.y + sign(xz.y) * select(0.0, FAR, abs(xz.y) >= end.y - 0.01)); }
    return vec3(xz.x, h - f32((at >> 16u) & 1u) * tile.w, xz.y);
}
fn land_uv(xz: vec2<f32>) -> vec2<f32> { return (xz - ground.place.xy) / ground.place.z + 0.5 / ground.place.w; }
fn land_normal(uv: vec2<f32>, level: f32) -> vec3<f32> {
    let s = textureSampleLevel(ground_slope, ground_samp, uv, level).xy;
    return normalize(vec3(s.x, sqrt(max(1.0 - dot(s, s), 0.0004)), s.y));
}

@vertex fn vs_land(@location(0) h: f32, @location(1) at: u32, @location(2) tile: vec4<f32>) -> V {
    var v: V;
    v.world = land_at(h, at, tile);
    v.clip = eye.view_proj * vec4(v.world, 1.0);
    v.normal = vec3(0.0, 1.0, 0.0);
    v.tangent = vec3(1.0, 0.0, 0.0);
    return v;
}
@vertex fn vs_land_depth(@location(0) h: f32, @location(1) at: u32, @location(2) tile: vec4<f32>) -> @invariant @builtin(position) vec4<f32> {
    return eye.view_proj * vec4(land_at(h, at, tile), 1.0);
}
struct L { @invariant @builtin(position) clip: vec4<f32>, @location(0) world: vec3<f32>, @location(1) old: vec3<f32> };
@vertex fn vs_land_pre(@location(0) h: f32, @location(1) at: u32, @location(2) tile: vec4<f32>) -> L {
    let p = land_at(h, at, tile);
    return L(eye.view_proj * vec4(p, 1.0), p, (frame.prev_view_proj * vec4(p, 1.0)).xyw);
}
fn land_first(l: L) -> vec4<f32> {
    let uv = land_uv(l.world.xz);
    let s = textureSample(ground_slope, ground_samp, uv).xy;
    return vec4(normalize(vec3(s.x, sqrt(max(1.0 - dot(s, s), 0.0004)), s.y)) * 0.5 + 0.5, 252.0 / 255.0);
}
@fragment fn fs_land_pre(l: L) -> @location(0) vec4<f32> { return land_first(l); }
@fragment fn fs_land_move(l: L) -> Moved {
    let here = l.clip.xy * frame.screen.zw - vec2(frame.shift.x, -frame.shift.y) * 0.5;
    return Moved(land_first(l), vec2(l.old.x, -l.old.y) / l.old.z * 0.5 + 0.5 - here);
}

/// Seen from above, for the grass that grows on it. `GREEN` is the colour in `meadow.wgsl`.
@fragment fn fs_land_map(l: L) -> @location(0) vec4<f32> {
    let uv = land_uv(l.world.xz);
    let n = land_normal(uv, 0.0);
    let w = land_weights(uv, l.world, n, 0.0);
    var grass = 0.0;
    var color = vec3(0.0);
    for (var i = 0u; i < 5u; i++) {
        if (ground.kinds[i].x == 15.0) {
            grass += w[i];
            color = select(vec3(0.095, 0.140, 0.030), ground.colors[i].rgb, ground.kinds[i].y > 0.5);
        }
    }
    // Ragged where it ends.
    return vec4(color, step(0.35 + 0.35 * noise2(l.world.xz * 1.7), grass) * step(0.62, n.y));
}

/// How much there is of each layer. Steep ground is rock by itself.
fn land_weights(uv: vec2<f32>, world: vec3<f32>, n: vec3<f32>, level: f32) -> array<f32, 5> {
    // A little chance hides the grid that it was painted on.
    let stray = (vec2(noise2(world.xz * 1.3), noise2(world.xz * 1.3 + 41.0)) + vec2(noise2(world.xz * 3.1), noise2(world.xz * 3.1 + 17.0)) - 1.0) * 0.8 / ground.place.w;
    let p = textureSampleLevel(ground_paint, ground_samp, uv + stray, level);
    let broken = (noise2(world.xz * 0.45 + world.y * 0.3) - 0.5) * 0.07;
    let bare = 1.0 - smoothstep(ground.bare.y, ground.bare.x, n.y + broken);
    let k = 1.0 - bare;
    return array<f32, 5>(max(1.0 - p.x - p.y - p.z - p.w, 0.0) * k, p.x * k, p.y * k + bare, p.z * k, p.w * k);
}

/// About what bounced light would be under an open sky.
fn open_light(n: vec3<f32>) -> vec3<f32> {
    let sky = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, 0.45) * 0.85;
    let below = frame.sun_color.rgb * max(frame.sun_dir.y, 0.0) * frame.sun_dir.w * 0.04 + sky * 0.15;
    return mix(below, sky, n.y * 0.5 + 0.5);
}

/// One layer at one place.
struct Bit { color: vec3<f32>, rough: f32, bend: vec3<f32>, gaps: f32, metal: f32, high: f32 };
fn land_flat(id: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, right: vec3<f32>, up: vec3<f32>) -> Bit {
    let mat = frame.materials[id];
    let detail = frame.shading.y;
    var a = textureSampleGrad(tex_a, samp, uv, id, dx, dy);
    var b = textureSampleGrad(tex_b, samp, uv, id, dx, dy);
    if (detail < 0.999) {
        // As in `fs`: clean tones and clear joints instead of every grain.
        var plain = textureSampleLevel(tex_a, samp, uv, id, 12.0).rgb;
        var calm = vec4(0.5, 0.5, 0.6, 1.0);
        let pattern = frame.ambient.w;
        if (pattern > 0.0) {
            let form = textureSampleGrad(tex_b, samp, uv, id, dx * 2.0, dy * 2.0);
            let tone = dot(textureSampleGrad(tex_a, samp, uv, id, dx * 5.6, dy * 5.6).rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[id].x;
            let k = clamp(tone, 0.3, 1.7) * 3.5;
            let steps = (floor(k) + smoothstep(0.35, 0.65, fract(k))) / 3.5;
            let joint = smoothstep(0.42, 0.62, form.w);
            plain *= mix(1.0, mix(0.45, 1.0, joint) * (0.55 + 0.45 * steps), pattern);
            calm = vec4(mix(vec2(0.5), form.xy, 0.4 * pattern), 0.6, mix(1.0, joint, 0.5 * pattern));
        }
        a = vec4(mix(plain, a.rgb, detail), a.w);
        b = mix(calm, b, detail);
    }
    let t = (b.xy * 2.0 - 1.0) * mat.w * frame.finest.w;
    let bright = dot(a.rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[id].x;
    return Bit(a.rgb, b.z, right * t.x + up * t.y, b.w, mat.y, bright * 0.5 + b.w * 0.5);
}
fn land_bit(layer: u32, world: vec3<f32>, n: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, dist: f32) -> Bit {
    let id = u32(ground.kinds[layer].x);
    // Larger than on walls, because land is seen from further away, and larger still in the distance, where the same picture would show again and again.
    let scale = log2(max(dist / 55.0, 1.0)) * 0.9;
    let level = floor(scale);
    let between = smoothstep(0.55, 1.0, scale - level);
    var bit = land_sized(id, world, n, dx, dy, exp2(-level) / (frame.materials[id].x * 1.35));
    if (between > 0.0) { bit = land_mix(bit, land_sized(id, world, n, dx, dy, exp2(-level - 1.0) / (frame.materials[id].x * 1.35)), between); }
    let bright = dot(bit.color, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[id].x;
    if (ground.kinds[layer].y > 0.5) { bit.color = ground.colors[layer].rgb * mix(1.0, clamp(bright, 0.3, 1.5), 0.45); }
    if (id == 15u) {
        // Meadows are never one green: fresh in hollows, dry on rises.
        let dry = noise2(world.xz * 0.031 + 21.0) * 0.6 + noise2(world.xz * 0.13 + 9.0) * 0.4;
        let grey = dot(bit.color, vec3(0.3, 0.6, 0.1));
        bit.color = mix(vec3(grey), bit.color, 0.72) * mix(vec3(0.86, 1.02, 0.94), vec3(1.52, 1.22, 0.96), dry);
    } else if (id == 10u && dist < 60.0) {
        // Plaster is smooth. Earth, sand and snow have grains and small stones.
        let near = smoothstep(60.0, 15.0, dist) * frame.shading.y;
        let p = world.xz + world.y * vec2(0.31, 0.17);
        let grit = noise2(p * 5.3) * 0.45 + noise2(p * 17.0) * 0.35 + noise2(p * 47.0) * 0.2;
        bit.color *= mix(1.0, 0.62 + 0.76 * grit, near * 0.8);
        bit.bend += vec3(noise2(p * 17.0 + 3.0) - 0.5, 0.0, noise2(p * 17.0 + 31.0) - 0.5) * 0.35 * near;
    }
    if (GRASS_GROWS && id == 15u) {
        if (frame.fire.w > 0.0) {
            let bare = 1.0 - grass_cover(world.xz);
            let grit = noise2(world.xz * 23.0) * 0.6 + noise2(world.xz * 61.0) * 0.4;
            let grey = dot(bit.color, vec3(0.3, 0.6, 0.1));
            bit.color = mix(bit.color, mix(vec3(grey), bit.color, 0.52) * vec3(1.08, 0.92, 0.88) * (0.72 + 0.55 * grit), bare * 0.9);
        }
        // Where single blades can't be made out any more, the ground takes on their colour.
        bit.color = mix(bit.color, frame.figures.yzw * (0.55 + 0.45 * bit.gaps), 0.45 * smoothstep(8.0, 46.0, dist));
    }
    return bit;
}
/// One material with its pictures `k` times to a metre.
fn land_sized(id: u32, world: vec3<f32>, n: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, k: f32) -> Bit {
    var bit: Bit;
    // Pictures come from above, and on steep ground from the side.
    let side = smoothstep(0.80, 0.62, n.y);
    if (side < 1.0) { bit = land_flat(id, vec2(world.x, -world.z) * k, vec2(dx.x, -dx.z) * k, vec2(dy.x, -dy.z) * k, vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0)); }
    if (side > 0.0) {
        let a = abs(n);
        let x = smoothstep(-0.12, 0.12, a.x - a.z);
        var wall: Bit;
        if (x < 1.0) { wall = land_flat(id, vec2(world.x, world.y) * k, dx.xy * k, dy.xy * k, vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0)); }
        if (x > 0.0) {
            let other = land_flat(id, vec2(world.z + 3.7, world.y) * k, dx.zy * k, dy.zy * k, vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0));
            if (x >= 1.0) { wall = other; } else { wall = land_mix(wall, other, x); }
        }
        if (side >= 1.0) { bit = wall; } else { bit = land_mix(bit, wall, side); }
    }
    return bit;
}
fn land_mix(a: Bit, b: Bit, k: f32) -> Bit {
    return Bit(mix(a.color, b.color, k), mix(a.rough, b.rough, k), mix(a.bend, b.bend, k), mix(a.gaps, b.gaps, k), mix(a.metal, b.metal, k), mix(a.high, b.high, k));
}

struct Top { bit: Bit, normal: vec3<f32>, id: u32 };
fn land_top(world: vec3<f32>) -> Top {
    let uv = land_uv(world.xz);
    let s = textureSampleBias(ground_slope, ground_samp, uv, frame.shift.z).xy;
    let n = normalize(vec3(s.x, sqrt(max(1.0 - dot(s, s), 0.0004)), s.y));
    let sharp = exp2(frame.shift.z);
    let dx = dpdx(world) * sharp; let dy = dpdy(world) * sharp;
    let dist = distance(world, eye.cam.xyz);
    let dots = max(length(dx.xz), length(dy.xz)) * ground.place.w / ground.place.z;
    var w = land_weights(uv, world, n, max(log2(dots), 0.0));
    // The two that there is most of.
    var i = 0u; var j = 1u;
    if (w[1] > w[0]) { i = 1u; j = 0u; }
    for (var k = 2u; k < 5u; k++) {
        if (w[k] > w[i]) { j = i; i = k; } else if (w[k] > w[j]) { j = k; }
    }
    var top = land_bit(i, world, n, dx, dy, dist);
    if (w[j] > 0.03) {
        let second = land_bit(j, world, n, dx, dy, dist);
        // Stones stick out of sand: what is high in its picture shows first. Far away they just fade into each other.
        let near = smoothstep(90.0, 25.0, dist);
        let soft = mix(0.9, 0.22, near);
        let lead = (w[j] - w[i]) / (w[i] + w[j]) + (second.high - top.high) * 0.7 * near * smoothstep(0.03, 0.25, w[j]);
        top = land_mix(top, second, smoothstep(-soft, soft, lead));
    }
    // No two places of a wide land are quite the same, or its pictures would show as a pattern.
    let broad = noise2(world.xz * 0.011) * 0.5 + noise2(world.xz * 0.043 + 7.0) * 0.3 + noise2(world.xz * 0.17 + 3.0) * 0.2;
    top.color *= mix(vec3(0.80, 0.84, 0.90), vec3(1.20, 1.14, 1.04), broad);
    return Top(top, n, u32(ground.kinds[i].x));
}

/*SURFACE
    let land = land_top(v.world);
    var o: Instance;
    o.scale_glow.w = 1.0;
    let mat_id = land.id;
    var mat = frame.materials[mat_id];
    mat.y = land.bit.metal;
    let a = vec4(land.bit.color, 0.0);
    let b = vec4(0.5, 0.5, land.bit.rough, land.bit.gaps);
    let detail = frame.shading.y;
    var shine = vec3(0.0);
    var ng = land.normal;
    if (frame.shading.z > 0.5 && !CAPTURE) {
        let facet = normalize(cross(dpdy(v.world), dpdx(v.world)));
        ng = select(-facet, facet, dot(facet, ng) > 0.0);
    }
    var n = normalize(ng + land.bit.bend);
    var albedo = land.bit.color;
SURFACE*/
