// Visual effects. Where a particle is follows from its number and the time alone, so nothing is stored or updated for any of them.
// `way` and `chance` are the same as in vfx.rs, which uses them for small pictures and sizes.

/// How one layer looks and moves. It only changes when somebody edits the effect.
struct Recipe {
    kinds: vec4<u32>,        // made of, faces, born in, on the ground
    flags: vec4<u32>,        // first picture, how many, 1 turned anyhow + 2 comes along
    size: vec4<f32>,         // size, how it differs, how much longer, streak
    line: vec4<f32>,         // trail, reach, life, how life differs
    place: vec4<f32>,        // half the width, half the height, raised by, softness at walls
    speed: vec4<f32>,        // speed, how it differs, cosine of the spread, outwards
    aim: vec4<f32>,          // w: how quickly it falls
    side: vec4<f32>,         // across aim, w: how the air slows it
    drift: vec4<f32>,        // w: what is left after a bounce
    stir: vec4<f32>,         // how much, size and speed of whirls, swirl in radians
    turn: vec4<f32>,         // pull, spin in radians, how brightness differs, flicker
    light: vec4<f32>,        // brightness, adds light, lit by the place, tears apart
    colors: array<vec4<f32>, 32>,  // w: strength
    grow: array<vec4<f32>, 8>,
};
/// Particles that were born one after the other.
struct Run {
    at: vec4<f32>,           // w: size
    rot: vec4<f32>,
    goal: vec4<f32>,         // where bolts end, w: 1 if they have such an end
    time: vec4<f32>,         // age of the effect, age of the first particle, seconds between two, height of the ground from the middle
    tint: vec4<f32>,
    ids: vec4<u32>,          // number of the first, seed, places on the way, steps along a line
    path: array<vec4<f32>, 16>, // where the effect has been, and when, newest first
};
@group(1) @binding(3) var shadow_map: texture_depth_2d_array;
@group(1) @binding(4) var shadow_samp: sampler_comparison;
@group(2) @binding(2) var before: texture_depth_2d;
@group(3) @binding(0) var pictures: texture_2d_array<f32>;
@group(3) @binding(1) var picture_sampler: sampler;
@group(3) @binding(2) var<uniform> r: Recipe;
@group(3) @binding(3) var<uniform> run: Run;

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    /// Life from 0 to 1, how far it is torn, the picture, and how soft it is at walls.
    @location(1) @interpolate(flat) more: vec4<f32>,
    /// w: strength.
    @location(2) color: vec4<f32>,
    @location(3) even: vec3<f32>,
    /// The sun as it falls on the picture: to the right, up and towards the camera.
    @location(4) sun: vec3<f32>,
    @location(5) world: vec3<f32>,
};

fn chance(n: u32, seed: u32) -> vec4<f32> {
    var v = vec4(n, seed, n ^ 0x9e3779b9u, seed + n * 31u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v = v ^ (v >> vec4(16u));
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return vec4<f32>(v & vec4(0xffffffu)) / 16777215.0;
}
fn around(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    return v * cos(angle) + cross(axis, v) * sin(angle) + axis * dot(axis, v) * (1.0 - cos(angle));
}
/// The height over the ground of something that jumps.
fn hop(height: f32, up: f32, age: f32) -> f32 {
    let g = max(r.aim.w, 0.1962);
    var h = max(height, 0.0); var v = up; var t = age;
    for (var i = 0; i < 5; i++) {
        let lands = (v + sqrt(v * v + 2.0 * g * h)) / g;
        if (t < lands) { return h + v * t - 0.5 * g * t * t; }
        t -= lands;
        v = (g * lands - v) * r.drift.w;
        h = 0.0;
        if (v < 0.15) { break; }
    }
    return 0.0;
}
/// Where a particle is born, from the middle of the effect, before the effect is turned.
fn birth(a: vec4<f32>) -> vec3<f32> {
    let t = a.x * 2.0 * PI; let up = a.y * 2.0 - 1.0;
    let ball = vec3(cos(t) * sqrt(max(1.0 - up * up, 0.0)), up, sin(t) * sqrt(max(1.0 - up * up, 0.0)));
    let half = r.place.x;
    switch (r.kinds.z) {
        case 1u: { return ball * half * pow(a.z, 1.0 / 3.0); }
        case 2u: { return ball * half; }
        case 3u: { return vec3(cos(t) * half, up * r.place.y, sin(t) * half); }
        case 4u: { return vec3(cos(t), 0.0, sin(t)) * half * sqrt(a.z) + vec3(0.0, up * r.place.y, 0.0); }
        case 5u: { return vec3(a.x * 2.0 - 1.0, 0.0, a.z * 2.0 - 1.0) * half + vec3(0.0, up * r.place.y, 0.0); }
        default: { return vec3(0.0); }
    }
}
/// Somewhere in the cone around the direction.
fn heading(b: vec4<f32>) -> vec3<f32> {
    let lean = clamp(1.0 - b.y * (1.0 - r.speed.z), -1.0, 1.0);
    let t = b.x * 2.0 * PI;
    return r.aim.xyz * lean + (r.side.xyz * cos(t) + cross(r.aim.xyz, r.side.xyz) * sin(t)) * sqrt(max(1.0 - lean * lean, 0.0));
}
fn way(n: u32, age: f32, born: f32) -> vec3<f32> {
    let a = chance(n, run.ids.y);
    let b = chance(n, run.ids.y ^ 0x5bd1e995u);
    let spot = birth(a);
    let dir = heading(b);
    var away = dir;
    if (r.kinds.z != 0u) { away = spot / max(length(spot), 1e-5); }
    let v = rotate(run.rot, dir * r.speed.x * (1.0 - r.speed.y * b.z) + away * r.speed.w);
    let start = rotate(run.rot, spot + vec3(0.0, r.place.z, 0.0));
    let k = r.side.w;
    let floor_at = run.time.w;
    var o: vec3<f32>;
    if (k < 0.01) {
        o = start + v * age - vec3(0.0, r.aim.w * 0.5 * age * age, 0.0);
    } else {
        let slowed = (1.0 - exp(-k * age)) / k;
        o = start + v * slowed - vec3(0.0, r.aim.w * (age - slowed) / k, 0.0);
    }
    if (r.kinds.w == 2u) { o.y = hop(start.y - floor_at, v.y, age) + floor_at; }
    if (r.stir.w != 0.0 || r.turn.x != 0.0) {
        let axis = rotate(run.rot, vec3(0.0, 1.0, 0.0));
        let along = axis * dot(axis, o);
        o = along + around((o - along) * exp(-r.turn.x * age), axis, r.stir.w * age);
    }
    o += r.drift.xyz * age;
    if (r.stir.x > 0.0) {
        let q = o / r.stir.y; let t = (born + age) * r.stir.z;
        let whirl = sin(q.yzx * 2.1 + t * vec3(1.1, 0.9, 1.3) + vec3(0.0, 2.0, 4.0)) + sin(q.zxy * 4.3 - t * vec3(1.7, 1.4, 1.9) + vec3(1.0, 5.0, 3.0)) * 0.6;
        o += whirl * r.stir.x * (1.0 - exp(-2.0 * age)) * 0.6;
    }
    // Resting and jumping ones stay above the ground. Those that vanish there are left out elsewhere.
    if (r.kinds.w == 1u || r.kinds.w == 2u) { o.y = max(o.y, floor_at); }
    return o;
}
/// Where the effect was at that age.
fn middle(at: f32) -> vec3<f32> {
    let count = run.ids.z;
    if (count < 2u || (r.flags.z & 2u) != 0u) { return run.at.xyz; }
    for (var i = 1u; i < count; i++) {
        let a = run.path[i]; let b = run.path[i - 1u];
        if (at >= a.w) { return mix(a.xyz, b.xyz, saturate((at - a.w) / max(b.w - a.w, 1e-4))); }
    }
    return run.path[count - 1u].xyz;
}
fn grown(t: f32) -> f32 {
    let x = t * 31.0; let i = min(u32(x), 30u);
    return mix(r.grow[i >> 2u][i & 3u], r.grow[(i + 1u) >> 2u][(i + 1u) & 3u], x - f32(i));
}
fn coloured(t: f32) -> vec4<f32> {
    let x = t * 31.0; let i = min(u32(x), 30u);
    return mix(r.colors[i], r.colors[i + 1u], x - f32(i));
}

/// Sideways jumps of a bolt at step `k`. Steps in between large jumps follow on from each other.
fn jag(n: u32, k: f32, beat: u32) -> vec2<f32> {
    let i = u32(k);
    let wide = mix(chance(n * 64u + (i >> 2u), run.ids.y ^ beat).xy, chance(n * 64u + (i >> 2u) + 1u, run.ids.y ^ beat).xy, f32(i & 3u) * 0.25) - 0.5;
    return wide * 1.5 + (chance(n * 64u + 32u + i, run.ids.y ^ beat).zw - 0.5) * 0.6;
}

fn sun_arrives(world: vec3<f32>) -> f32 {
    for (var i = 0u; i < 2u; i++) {
        let q = frame.shadow_proj[i] * vec4(world, 1.0);
        if (max(abs(q.x), abs(q.y)) < 0.95 && q.z > 0.0 && q.z < 1.0) {
            return textureSampleCompareLevel(shadow_map, shadow_samp, q.xy * vec2(0.5, -0.5) + 0.5, i, q.z - 0.0005);
        }
    }
    return 1.0;
}
/// Light that reaches a place from everywhere but the sun.
fn even_light(world: vec3<f32>) -> vec3<f32> {
    var sum = frame.ambient.rgb + mix(frame.sky_ground.rgb, frame.sky_horizon.rgb, 0.7) * 0.45 * min(frame.sky_top.w, 1.0);
    var left = lamps_near(world);
    loop {
        if (left == 0u) { break; }
        let l = frame.lights[firstTrailingBit(left)];
        left &= left - 1u;
        let way = l.pos_range.xyz - world;
        let d2 = dot(way, way);
        if (d2 > l.pos_range.w * l.pos_range.w) { continue; }
        var p = 0.16 / (d2 + 0.12);
        let edge = d2 / (l.pos_range.w * l.pos_range.w);
        p *= (1.0 - edge * edge) * (1.0 - edge * edge);
        if (l.color_kind.w > 0.5) { p *= smoothstep(l.dir_cos.w, l.extra.x, dot(-normalize(way), l.dir_cos.xyz)); }
        sum += l.color_kind.rgb * p;
    }
    return sum;
}

fn nothing() -> V {
    var o: V;
    o.clip = vec4(0.0, 0.0, -1.0, 1.0);
    return o;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
    let n = run.ids.x + i;
    let c = chance(n, run.ids.y ^ 0x2545f491u);
    let old = run.time.y - run.time.z * f32(i);
    let born = run.time.x - old;
    let life = r.line.z * (1.0 - r.line.w * c.x);
    if (old < 0.0 || old > life) { return nothing(); }
    let t = old / life;
    let scale = run.at.w;
    let side = f32(vi & 1u) * 2.0 - 1.0;
    let own = coloured(t);
    let wave = (sin(run.time.x * 23.0 + c.y * 40.0) * 0.6 + sin(run.time.x * 37.0 + c.z * 40.0) * 0.4) * 0.5 + 0.5;
    var strength = own.w * (1.0 - r.turn.w * wave) * run.tint.w;
    let size = r.size.x * (1.0 - r.size.y * c.y) * grown(t) * scale;
    if (strength <= 0.0005 || size <= 0.0) { return nothing(); }
    let base = middle(born);
    // How wide one pixel is a metre away.
    let pixel = 2.0 * frame.up.w * frame.screen.w;
    var o: V;
    var at: vec3<f32>;
    var off = vec3(0.0);
    var right = frame.right.xyz; var up = frame.up.xyz;
    if (r.kinds.x == 0u) {
        let here = way(n, old, born);
        if (r.kinds.w == 3u && here.y < run.time.w) { return nothing(); }
        at = base + here * scale;
        let corner = vec2(side, f32(vi >> 1u) * 2.0 - 1.0);
        let dist = max(distance(at, eye.cam.xyz), 0.01);
        var turn = select(0.0, c.z * 2.0 * PI, (r.flags.z & 1u) != 0u) + r.turn.y * old * select(-1.0, 1.0, c.w > 0.5 || r.kinds.y == 3u);
        var long = r.size.z;
        var lift = 0.0;
        let to_cam = (eye.cam.xyz - at) / dist;
        switch (r.kinds.y) {
            case 1u: {
                let later = way(n, old + 0.02, born + 0.0);
                let flight = (later - here) * scale * 50.0;
                let fast = length(flight);
                up = select(vec3(0.0, 1.0, 0.0), flight / max(fast, 1e-4), fast > 0.02);
                // Seen from behind it is a dot, not a line.
                let seen = length(cross(up, to_cam));
                right = cross(up, to_cam) / max(seen, 1e-3);
                long = max(long + fast * r.size.w / max(size, 1e-4) * 2.0, 1.0);
                turn = 0.0;
            }
            case 2u: {
                up = vec3(0.0, 1.0, 0.0);
                right = normalize(cross(up, to_cam) + vec3(1e-5, 0.0, 0.0));
                turn = clamp(turn, -0.35, 0.35) * f32((r.flags.z & 1u) != 0u);
                lift = 1.0;
            }
            case 3u: {
                right = rotate(run.rot, vec3(1.0, 0.0, 0.0));
                up = rotate(run.rot, vec3(0.0, 0.0, -1.0));
            }
            case 4u: {
                let axis = normalize(vec3(c.y, c.w, c.x) * 2.0 - 0.999);
                right = around(vec3(1.0, 0.0, 0.0), axis, turn);
                up = around(vec3(0.0, 1.0, 0.0), axis, turn);
                turn = 0.0;
            }
            default: {}
        }
        // Never thinner than about a pixel: fade instead, so it does not flicker.
        let least = dist * pixel * 1.3;
        let shown = max(size, least);
        strength *= (size / shown) * (size / shown);
        let s = sin(turn); let co = cos(turn);
        let q = vec2(corner.x, (corner.y + lift) * long) * 0.5 * shown;
        off = right * (q.x * co - q.y * s) + up * (q.x * s + q.y * co);
        let turned = vec3(right * co + up * s);
        let up2 = up * co - right * s;
        // Not in the face of whoever stands in it.
        if (r.kinds.y != 3u) { strength *= smoothstep(0.12, 0.45, dist / (size * 0.5 + 0.35)); }
        // The picture is upside down in its file, and some are seen the other way round.
        let flip = select(1.0, -1.0, (r.flags.z & 1u) != 0u && c.x > 0.5 && r.kinds.y != 3u);
        o.uv = vec2(corner.x * flip, -corner.y) * 0.5 + 0.5;
        let which = r.flags.x + min(u32(c.w * f32(r.flags.y)), r.flags.y - 1u);
        o.more = vec4(t, r.light.w * t, f32(which), r.place.w * scale);
        if (r.light.z > 0.0) {
            let front = cross(turned, up2);
            let sun = frame.sun_color.rgb * frame.sun_dir.w / PI;
            o.sun = vec3(dot(turned, frame.sun_dir.xyz) * flip, dot(up2, frame.sun_dir.xyz), dot(front * sign(dot(front, to_cam) + 1e-4), frame.sun_dir.xyz));
            o.even = even_light(at);
            // The colour of the sun goes along in the strength of its direction, as one number for each part would be three more.
            let arrives = sun_arrives(at + frame.sun_dir.xyz * 0.05);
            o.sun *= arrives;
            o.even += sun * arrives * 0.25;
        }
    } else {
        let steps = f32(run.ids.w);
        let k = f32(vi >> 1u) / steps;
        var along: vec3<f32>;
        var taper = 1.0;
        if (r.kinds.x == 1u) {
            let back = min(r.line.x, old);
            let here = old - back * k;
            at = way(n, here, born) * scale;
            along = way(n, here + 0.015, born) * scale - at;
            at += base;
            if (r.kinds.w == 3u && at.y - base.y < run.time.w * scale) { return nothing(); }
            taper = pow(1.0 - k, 0.8);
        } else {
            let a = chance(n, run.ids.y);
            let start = base + rotate(run.rot, birth(a) + vec3(0.0, r.place.z, 0.0)) * scale;
            let straight = rotate(run.rot, heading(chance(n, run.ids.y ^ 0x5bd1e995u))) * r.line.y * scale;
            let end = select(start + straight, run.goal.xyz, run.goal.w > 0.5);
            let all = end - start;
            let dir = all / max(length(all), 1e-4);
            let a1 = normalize(cross(dir, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(dir.y) > 0.9)));
            let a2 = cross(dir, a1);
            let beat = u32((born + old) * r.stir.z * 12.0 + c.w * 7.0);
            let much = r.stir.x * scale;
            let held = smoothstep(0.0, 0.15, k) * smoothstep(0.0, 0.15, 1.0 - k);
            let j = jag(n, f32(vi >> 1u), beat) * much * held;
            at = start + all * k + a1 * j.x + a2 * j.y;
            along = all;
            taper = smoothstep(-0.05, 0.1, k) * mix(1.0, 0.55, k);
        }
        let to_cam = eye.cam.xyz - at;
        let dist = max(length(to_cam), 0.01);
        let across = cross(along, to_cam);
        let wide = size * taper;
        let shown = max(wide, dist * pixel * 1.6);
        strength *= wide / shown;
        off = across / max(length(across), 1e-6) * side * shown * 0.5;
        o.uv = vec2(side, k);
        o.more = vec4(t, 0.0, -1.0, r.place.w * scale);
        if (r.light.z > 0.0) {
            o.even = even_light(at) + frame.sun_color.rgb * frame.sun_dir.w / PI * 0.6 * sun_arrives(at);
        }
    }
    o.world = at + off;
    o.clip = eye.view_proj * vec4(o.world, 1.0);
    o.color = vec4(own.rgb * run.tint.rgb * r.light.x * (1.0 - r.turn.z * c.w), strength);
    return o;
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    var a = v.color.w;
    var color = v.color.rgb;
    var light = vec3(1.0);
    if (v.more.z < 0.0) {
        let x = max(1.0 - v.uv.x * v.uv.x, 0.0);
        let core = pow(x, 6.0);
        a *= x * x * 0.45 + core * 0.55;
        // The middle of a line is hotter than its edge.
        color = mix(color, color * (1.0 + core * 1.5) + dot(color, vec3(0.3)) * core * 0.5, r.light.y);
        light = v.even;
    } else {
        var p = textureSample(pictures, picture_sampler, v.uv, u32(v.more.z + 0.5));
        // Kept as its root, so that faint parts have enough steps.
        p.a *= p.a;
        a *= p.a;
        if (v.more.y > 0.0) {
            let gone = smoothstep(v.more.y - 0.06, v.more.y + 0.26, p.b * 0.75 + p.a * 0.25);
            a *= mix(1.0, gone, min(v.more.y * 6.0, 1.0));
        }
        // What shines is hottest in its middle: brighter and paler there, deeper in colour at the edge.
        let most = max(max(color.r, color.g), max(color.b, 1e-4));
        let heat = most * (0.3 + 1.15 * p.b) * pow(color / most, vec3(mix(1.3, 0.75, p.b)));
        color = mix(color * (0.55 + 0.45 * p.b), heat, r.light.y);
        if (r.light.z > 0.0) {
            let side = p.rg * 2.0 - 1.0;
            let n = vec3(side, sqrt(max(1.0 - dot(side, side), 0.0)));
            // Smoke and leaves let some of the light through.
            let falls = max(dot(n, v.sun) * 0.75 + 0.25 * length(v.sun), 0.0);
            light = v.even * (0.75 + 0.35 * n.y) + frame.sun_color.rgb * frame.sun_dir.w / PI * falls;
        }
    }
    if (a < 0.0005) { discard; }
    // Very bright colours lean towards their neighbour, as in real fire: red becomes orange and not pink.
    let top = max(color.r, max(color.g, color.b));
    if (top > 1.0) {
        let low = min(color.r, min(color.g, color.b));
        let part = (color - low) / max(top - low, 1e-4);
        color = low + (top - low) * pow(part, vec3(1.0 / (1.0 + 0.32 * log2(top))));
    }
    color *= mix(vec3(1.0), light, r.light.z);
    let dist = 1.0 / max(v.clip.w, 1e-6);
    if (v.more.w > 0.0) {
        let wide = textureDimensions(before);
        if (wide.x > 1u) {
            let there = textureLoad(before, min(vec2<u32>(v.clip.xy), wide - 1u), 0);
            a *= saturate((0.05 / max(there, 1e-6) - dist) / v.more.w);
        }
    }
    let cover = a * (1.0 - r.light.y);
    var out = color * a;
    if (frame.mist.w > 0.0) {
        let thick = frame.mist.w * (0.35 + exp(-max(v.world.y, 0.0) * 0.45));
        let air = 1.0 - exp(-thick * dist);
        out = mix(out, frame.mist.rgb * cover, air);
    }
    return vec4(out, cover);
}
