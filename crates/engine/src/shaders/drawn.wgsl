// Drawn figures and backgrounds: flat pictures and strands of hair, blended from the back to the front.
struct Copy {
    pos: vec4<f32>,          // w: brightness
    rot: vec4<f32>,
    size: vec4<f32>,         // x is below 0 when it looks to the left, w: how far the eyes are open
    tint: vec4<f32>,
    sway: vec4<f32>,         // xy: how far loose things lag behind, in metres, z: seed, w: look aside
    first: vec4<u32>,        // x: first joint, y: joints, z: first colour
};
@group(1) @binding(0) var<storage, read> copies: array<Copy>;
@group(1) @binding(1) var<storage, read> joints: array<mat3x4<f32>>;
@group(1) @binding(2) var<storage, read> colors: array<vec4<f32>>;
@group(1) @binding(3) var sheet: texture_2d<f32>;
@group(1) @binding(4) var sheet_sampler: sampler;

struct D {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) kind: vec4<u32>,   // kind, first colour
    @location(2) more: vec4<f32>,
    @location(3) world: vec3<f32>,
    @location(4) @interpolate(flat) tint: vec4<f32>,
};

@vertex fn vs(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) info: vec4<f32>, @location(3) more: vec4<f32>,
              @location(4) bones: vec2<u32>, @builtin(instance_index) i: u32) -> D {
    let c = copies[i];
    var p = pos;
    if (info.w < 0.0) {
        // Petals and leaves: they fly through their room, turn over and come in again on the other side.
        let room = vec2<f32>(bones) * 0.01;
        let time = eye.cam.w;
        let own = more.z * 40.0;
        var way = more.xy + info.xy * time * (0.65 + 0.7 * more.z);
        way += vec2(sin(time * 0.9 + own), 0.4 * sin(time * 1.3 + own * 2.0)) * 0.35;
        let part = fract(way / room + 0.5);
        let turn = own + time * (more.z - 0.5) * 4.0;
        let edge = min(min(part.x, 1.0 - part.x), min(part.y, 1.0 - part.y));
        var q = (p - more.xy) * smoothstep(0.0, 0.05, edge);
        q.y *= 0.35 + 0.65 * abs(cos(time * (1.0 + more.z) + own));
        p = (part - 0.5) * room + vec2(q.x * cos(turn) - q.y * sin(turn), q.x * sin(turn) + q.y * cos(turn));
    }
    if (info.w == 1.0) { p.y = more.x + (p.y - more.x) * c.size.w; }
    p.x += info.z * c.sway.w;
    if (c.first.y > 0u) {
        let q = vec4(p, 0.0, 1.0);
        let a = (q * joints[c.first.x + bones.x]).xy;
        let b = (q * joints[c.first.x + bones.y]).xy;
        p = mix(a, b, info.x);
    }
    if (info.y != 0.0 && info.w >= 0.0) {
        // Everything moves a little by itself, each lock in its own time.
        let time = eye.cam.w;
        let own = select(pos.x * 1.7, fract(more.x) * 37.0, info.w >= 2.0) + c.sway.z;
        let wind = vec2(sin(time * 1.3 + own) + 0.5 * sin(time * 2.9 + own * 2.3 - info.y * 2.0), 0.35 * sin(time * 1.9 + own * 1.7)) * 0.012;
        let lag = c.sway.xy * (0.85 + 0.3 * fract(own * 0.37));
        let gust = vec2(sin(c.pos.x * 0.35 + pos.x * 0.35 - time * 1.5) * (0.6 + 0.4 * sin(time * 0.37 + c.pos.x * 0.11)), 0.0) * 0.016;
        p += (lag + wind + gust) * info.y;
    }
    let world = c.pos.xyz + rotate(c.rot, vec3(p * c.size.xy, 0.0));
    var out: D;
    out.clip = eye.view_proj * vec4(world, 1.0);
    out.uv = uv;
    out.kind = vec4(u32(max(info.w, 0.0)), c.first.z, 0u, 0u);
    out.more = select(more, vec4(0.0), info.w < 0.0);
    out.world = world;
    out.tint = vec4(c.tint.rgb, c.pos.w);
    return out;
}

/// Mixing is done with colours as they are drawn, not as amounts of light.
fn drawn(c: vec4<f32>) -> vec3<f32> { return sqrt(c.rgb); }

fn hair(d: D, step: f32) -> vec4<f32> {
    let at = d.kind.y + (d.kind.x - 2u) / 2u * 6u;
    let fine = (d.kind.x & 1u) == 1u;
    let dark = drawn(colors[at]); let mid = drawn(colors[at + 1u]); let light = drawn(colors[at + 2u]);
    let tip = drawn(colors[at + 3u]); let ink = drawn(colors[at + 4u]); let shine = drawn(colors[at + 5u]);
    let t = d.uv.x; let v = d.uv.y;
    let half_width = floor(d.more.x);
    let seed = fract(d.more.x);
    let tone = saturate(d.more.y);
    let h = d.more.z;
    let wide = max(d.more.w, 0.0);
    let cover = saturate((wide - abs(v)) / step + 0.5);
    let u = clamp(v / max(wide, 0.05), -1.0, 1.0);

    // From the root to the tip.
    var c = mix(dark, mid, 0.35);
    c = mix(c, mix(dark, mid, 0.85), smoothstep(0.0, max(h - 0.18, 0.03), t));
    c = mix(c, mix(mid, light, 0.35), smoothstep(h - 0.2, h, t));
    c = mix(c, mid, smoothstep(h, min(h + 0.16, 0.75), t));
    c = mix(c, mix(dark, mid, 0.72), smoothstep(min(h + 0.16, 0.75), 0.82, t));
    c = mix(c, mix(tip, mid, 0.25), smoothstep(0.72, 1.0, t));
    // One side of each lock lies in the shade.
    c = mix(c, dark, smoothstep(0.42, 0.62, u) * select(0.42, 0.25, fine));

    if (half_width > 2.0) {
        // Single hairs, each with a beginning and an end.
        let count = clamp(half_width * 0.8, 2.0, 30.0);
        let x = u * count;
        let id = vec2(floor(x), floor(seed * 977.0));
        let r = hash2(id); let r2 = hash2(id + 61.0); let r3 = hash2(id + 131.0);
        let across = abs(fract(x) - 0.5);
        let blur = max(step / max(wide, 0.05) * count, 0.001);
        let far = smoothstep(0.5, 1.4, blur);
        let begin = r * 0.6; let long = 0.22 + 0.3 * r2;
        let k = saturate((t - begin) / long);
        let line = (0.08 + 0.12 * r3) * 4.0 * k * (1.0 - k);
        let hairline = mix(saturate((line - across) / blur + 0.5) * step_up(line), line * 2.0, far);
        c = mix(c, select(dark, light, r3 > 0.68), hairline * (0.35 + 0.45 * r2));
        // The ring of light, broken up hair by hair.
        let place = h + (r2 - 0.5) * 0.055 + abs(u) * 0.03;
        let reach = 0.025 + 0.055 * r3;
        let near = saturate(1.0 - abs(t - place) / reach);
        let gleam = 0.42 * sqrt(near);
        let ring = mix(saturate((gleam - across) / blur + 0.5) * step_up(gleam), gleam * 2.0, far);
        c = mix(c, shine, ring * (0.6 + 0.35 * r));
        let glow = (t - h) * 9.0;
        c = mix(c, light, 0.28 * exp(-glow * glow));
    }
    c = mix(mix(dark, ink, 0.45), c, tone);
    // The drawn line around it.
    let line = select(min(1.5, 0.4 + wide * 0.2), 0.55, fine);
    let edge = saturate((abs(v) - (wide - line)) / step + 0.5);
    c = mix(c, select(ink, mix(ink, mid, 0.35), fine), edge * select(1.0, 0.75, fine));
    return vec4(c * c * cover, cover);
}
fn step_up(v: f32) -> f32 { return step(0.004, v); }

@fragment fn fs(d: D) -> @location(0) vec4<f32> {
    let across = max(fwidth(d.uv.y), 1e-4);
    var at = d.uv;
    if (d.kind.x == 0u && d.more.w != 0.0) {
        // Water: small waves run through the picture.
        let time = eye.cam.w;
        let y = d.world.y * 9.0;
        at.x += d.more.w * (sin(y * 2.3 + time * 1.7 + d.world.x * 0.7) + 0.6 * sin(y * 5.1 - time * 2.3)) / f32(textureDimensions(sheet).x);
    }
    let picture = textureSample(sheet, sheet_sampler, at);
    var c = picture;
    if (d.kind.x >= 2u) { c = hair(d, across); }
    else if (d.kind.x == 0u) { c = vec4(c.rgb * (1.0 + d.more.x), c.a); }
    if (c.a < 0.002) { discard; }
    c = vec4(c.rgb * d.tint.rgb * d.tint.w, c.a);
    if (d.kind.x == 0u && d.more.y > 0.0) {
        let own = eye.cam.w * 2.1 + floor(d.world.x * 1.3) * 1.7;
        let now = 1.0 - d.more.z * (0.5 + 0.5 * sin(own) * sin(own * 1.7 + 1.0));
        return vec4(c.rgb * d.more.y * now, 0.0);
    }
    if (frame.weather.w > 0.0) {
        // Far things fade into the sky.
        let way = d.world - eye.cam.xyz;
        let dist = length(way);
        let far = 1.0 - exp(-pow(dist * frame.weather.w * 0.0016, 1.3));
        let dir = way / max(dist, 0.001);
        c = vec4(mix(c.rgb, clear_sky(normalize(vec3(dir.x, max(dir.y, 0.02), dir.z))) * c.a, far), c.a);
    }
    return c;
}
