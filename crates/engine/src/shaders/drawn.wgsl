// Drawn figures and backgrounds: flat pictures and strands of hair, blended from the back to the front.
struct Copy {
    pos: vec4<f32>,          // w: brightness
    rot: vec4<f32>,
    size: vec4<f32>,         // x is below 0 when it looks to the left, w: how far the eyes are open
    tint: vec4<f32>,
    sway: vec4<f32>,         // xy: how far loose things lag behind, in metres, z: seed, w: look aside
    first: vec4<u32>,        // x: first joint, y: joints, z: first colour, w: which face it shows
};
@group(1) @binding(0) var<storage, read> copies: array<Copy>;
@group(1) @binding(1) var<storage, read> joints: array<mat3x4<f32>>;
@group(1) @binding(2) var<storage, read> colors: array<vec4<f32>>;
@group(1) @binding(3) var sheet: texture_2d<f32>;
@group(1) @binding(4) var sheet_sampler: sampler;
@group(1) @binding(5) var relief: texture_2d<f32>;      // leans to the right and down, how deep inside, w: whether there is something
@group(2) @binding(3) var shadow_map: texture_depth_2d_array;
@group(2) @binding(4) var shadow_samp: sampler_comparison;

struct D {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) kind: vec4<u32>,   // kind, first colour
    @location(2) more: vec4<f32>,
    @location(3) world: vec3<f32>,
    @location(4) @interpolate(flat) tint: vec4<f32>,
    @location(5) side: vec3<f32>,
};

@vertex fn vs(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) info: vec4<f32>, @location(3) more: vec4<f32>,
              @location(4) bones: vec2<u32>, @location(5) side: vec2<f32>, @builtin(instance_index) i: u32) -> D {
    let c = copies[i];
    var p = pos;
    var across = side;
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
        let a = (q * joints[c.first.x + (bones.x & 0xffffu)]).xy;
        let b = (q * joints[c.first.x + bones.y]).xy;
        p = mix(a, b, info.x);
        let v = vec4(side, 0.0, 0.0);
        across = mix((v * joints[c.first.x + (bones.x & 0xffffu)]).xy, (v * joints[c.first.x + bones.y]).xy, info.x);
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
    // Parts of another face shrink to nothing.
    if (info.w >= 0.0 && (bones.x >> 16u) != 0u && ((bones.x >> (16u + c.first.w)) & 1u) == 0u) { p = vec2(0.0); }
    let world = c.pos.xyz + rotate(c.rot, vec3(p * c.size.xy, 0.0));
    var out: D;
    out.clip = eye.view_proj * vec4(world, 1.0);
    out.uv = uv;
    out.kind = vec4(u32(max(info.w, 0.0)), c.first.z, 0u, 0u);
    out.more = select(more, vec4(0.0), info.w < 0.0);
    out.world = world;
    out.side = rotate(c.rot, vec3(across * sign(c.size.xy), 0.0));
    out.tint = vec4(c.tint.rgb, c.pos.w);
    return out;
}

/// Mixing is done with colours as they are drawn, not as amounts of light.
fn drawn(c: vec4<f32>) -> vec3<f32> { return sqrt(c.rgb); }

fn hair(d: D, step: f32, along: f32) -> vec4<f32> {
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

    let broad = half_width > 7.0 && !fine;
    // From the root to the tip: one colour, a little darker where it grows, and the colour of the ends.
    let soft = step / max(wide, 0.05);
    let root = 1.0 - smoothstep(0.0, max(h * 0.8, 0.04), t);
    var c = mix(mid, mix(mid, light, 0.5), smoothstep(0.55, -0.6, u) * (1.0 - t * 0.6));
    c = mix(c, tip, smoothstep(0.45, 1.0, t) * 0.75);
    c = mix(c, mix(dark, mid, 0.5), root * select(0.6, 0.12, broad));
    let shade = mix(mix(dark, tip, 0.2), mid, 0.22);
    // One side lies in the shade, with a hard edge that wanders along the lock.
    let side = 0.52 + 0.2 * sin(t * 6.0 + seed * 40.0) - 0.22 * t;
    // The edge of the shade is crisp near the tip and melts away towards the root.
    let melt = soft + select(0.0, 0.3 * (1.0 - t), broad);
    var dim = smoothstep(side - melt, side + melt, u) * select(0.8, 0.4, fine);
    // Broad locks grow out of one calm mass: shade and lines only begin further down.
    let parted = select(1.0, smoothstep(0.08, 0.5, t), broad);
    dim *= parted;
    if (broad) {
        // Broad locks are made of smaller ones, which part towards the tip. Each throws a shade on the next one.
        let parts = clamp(half_width * 0.055, 1.0, 3.0);
        let x = u * parts + seed * 7.0 + 0.3 * sin(t * 4.0 + seed * 40.0);
        let r = hash2(vec2(floor(x), floor(seed * 613.0)));
        let e = fract(x);
        let blur = clamp(soft * parts, 0.001, 0.5);
        let begin = 0.1 + r * 0.4;
        let grow = saturate((t - begin) / 0.5);
        let near = 1.0 - smoothstep(0.2, 0.5, blur);
        let thrown = 0.34 * sqrt(grow);
        dim = max(dim, (1.0 - smoothstep(thrown - blur, thrown + blur, e)) * step_up(grow) * 0.42 * near * parted);
        c = mix(c, shade, dim);
        let gap = 0.02 * sin(min(grow, 1.0) * 2.6) + 0.006 * grow;
        c = mix(c, mix(ink, dark, 0.45), saturate((gap - min(e, 1.0 - e)) / blur + 0.5) * step_up(gap) * 0.45 * near * min(1.0, gap * 2.0 / blur));
    } else {
        c = mix(c, shade, dim);
    }
    if (half_width > 2.0 && !fine) {
        // Single hairs, each with a beginning and an end. From further away only the calm shapes are left.
        let count = clamp(half_width * 0.1, 1.5, 4.5);
        let x = u * count;
        let id = vec2(floor(x), floor(seed * 977.0));
        let r = hash2(id); let r2 = hash2(id + 61.0); let r3 = hash2(id + 131.0);
        let across = abs(fract(x) - 0.5);
        let blur = max(soft * count, 0.001);
        let near = 1.0 - smoothstep(0.35, 0.9, blur);
        let k = saturate((t - r * 0.45) / (0.35 + 0.35 * r2));
        let line = (0.022 + 0.03 * r3) * 4.0 * k * (1.0 - k);
        c = mix(c, mix(shade, ink, 0.55), saturate((line - across) / blur + 0.5) * step_up(line) * (0.2 + 0.35 * r2) * near * min(1.0, line * 2.0 / blur));
        // Where the head turns towards the light, a broad band is a little brighter. Hair is matt, so it stays soft.
        c = mix(c, mix(light, shine, 0.6), smoothstep(0.2, 0.0, abs(t - h + 0.1)) * (1.0 - dim) * 0.4);
    }
    if (broad) {
        // Round, not flat: both sides turn away from the light, and more so near the tip.
        c = mix(c, shade, smoothstep(0.25, 1.0, abs(u + 0.15)) * (0.22 + 0.3 * t) * (1.0 - dim));
    }
    c = mix(mix(dark, ink, 0.45), c, tone);
    // The drawn line around it.
    let line = select(min(1.0, 0.3 + wide * 0.12), 0.5, fine);
    // A line thinner than a pixel only counts for the part of it that it covers.
    let edge = saturate((abs(v) - (wide - line)) / step + 0.5) * min(1.0, 1.6 * line / step);
    c = mix(c, select(ink, mix(ink, mid, 0.35), fine), edge * select(mix(0.1, 0.46, parted), 0.75, fine) * select(1.0, 0.6, !broad && !fine));
    return vec4(c * c * cover, cover);
}
/// How much light arrives through one shadow map. Soft by a few reads around it.
fn arrives(layer: u32, world: vec3<f32>, wide: f32, turn: f32) -> f32 {
    let q = frame.shadow_proj[layer] * vec4(world, 1.0);
    if (q.w <= 0.0) { return 1.0; }
    let at = q.xyz / q.w;
    if (any(abs(at.xy) > vec2(0.98)) || at.z <= 0.0 || at.z >= 1.0) { return 1.0; }
    let uv = at.xy * vec2(0.5, -0.5) + 0.5;
    let r = max(wide / (frame.shadow_info[layer].z * q.w), 1.2 / frame.misc.w);
    var sum = 0.0;
    for (var i = 0; i < 6; i++) {
        let a = f32(i) * 2.39996 + turn;
        sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(cos(a), sin(a)) * r * sqrt((f32(i) + 0.5) / 6.0), layer, at.z - 0.0002);
    }
    return sum / 6.0;
}
fn sun_arrives(world: vec3<f32>, turn: f32) -> f32 {
    for (var i = 0u; i < 2u; i++) {
        let at = (frame.shadow_proj[i] * vec4(world, 1.0)).xy;
        let edge = max(abs(at.x), abs(at.y));
        if (edge < 0.95) { return mix(arrives(i, world, 0.07, turn), 1.0, select(0.0, smoothstep(0.75, 0.95, edge), i == 1u)); }
    }
    return 1.0;
}

/// Real light on a painted surface. The paint stays what it is where the sun falls on it squarely.
fn shine_on(c: vec4<f32>, d: D, n: vec3<f32>, face: vec3<f32>, along: vec3<f32>, much: f32) -> vec3<f32> {
    let to_cam = normalize(eye.cam.xyz - d.world);
    let turn = fract(52.9829189 * fract(dot(d.clip.xy, vec2(0.06711056, 0.00583715)))) * 6.2832;
    let hairy = d.kind.x >= 2u;
    let paint = c.rgb;
    let edge = 1.0 - saturate(dot(n, face));
    var day = vec3(1.0);
    var more = vec3(0.0);
    if (frame.sun_dir.w > 0.5) {
        let l = frame.sun_dir.xyz;
        // Lying flat it catches the shadows at its feet, standing it must not lie in its own.
        let lit = sun_arrives(d.world + l * mix(0.3, 0.03, smoothstep(0.6, 0.9, abs(face.y))), turn);
        let hue = frame.sun_color.rgb / max(max(frame.sun_color.r, frame.sun_color.g), max(frame.sun_color.b, 0.001));
        let turned = dot(n, l) - dot(face, l);
        // Shade is cool, but skin and other warm colours stay warm in it, as light wanders inside them.
        let warm = saturate((paint.r - paint.b) / max(paint.r, 0.02));
        let cool = mix(mix(vec3(0.44, 0.49, 0.68), vec3(0.68, 0.54, 0.56), warm), frame.sky_top.rgb / max(max(frame.sky_top.r, frame.sky_top.g), max(frame.sky_top.b, 0.001)), 0.12);
        day = mix(cool, mix(vec3(1.0), hue, 0.6), lit) * max(1.0 + turned * mix(0.16, 0.5, lit), 0.25);
        // The sun behind it draws a bright line around it, and comes through what is thin.
        let behind = saturate(0.25 - dot(face, l));
        let rim = pow(edge, 1.3) * saturate(turned * 1.6);
        more += frame.sun_color.rgb * lit * (paint * 0.9 + 0.05 * c.a) * rim * (0.35 + 1.3 * behind);
        let metal = select(0.0, d.more.z, d.kind.x == 0u && d.more.y <= 0.0);
        if (metal > 0.0) {
            // Metal shows the sun as a spot with a hard edge, and the sky along its rounded sides.
            let bent = normalize(n + (n - face) * 1.6);
            let s = dot(bent, normalize(l + to_cam));
            let spot = smoothstep(0.90, 0.925, s) * 0.55 + smoothstep(0.965, 0.98, s) * 0.8;
            more += metal * (frame.sun_color.rgb * lit * spot * (paint * 1.1 + 0.02 * c.a) + frame.sky_horizon.rgb * (paint * 1.3 + 0.015 * c.a) * smoothstep(0.35, 0.8, edge) * 0.5);
        }
        if (hairy) {
            let s = dot(along, normalize(l + to_cam));
            more += frame.sun_color.rgb * lit * c.a * (0.03 + paint * 0.35) * pow(sqrt(max(1.0 - s * s, 0.0)), 90.0) * saturate(0.4 + turned);
        }
    } else {
        day = vec3(max(1.0 + 0.4 * (dot(n, vec3(0.25, 0.85, 0.46)) - dot(face, vec3(0.25, 0.85, 0.46))), 0.3));
    }
    var left = lamps_near(d.world);
    var lamps = vec3(0.0);
    loop {
        if (left == 0u) { break; }
        let i = firstTrailingBit(left); left &= left - 1u;
        let l = frame.lights[i];
        let way = l.pos_range.xyz - d.world;
        let dist2 = dot(way, way);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let dir = way * inverseSqrt(dist2);
        let q = dist2 / range2;
        let window = saturate(1.0 - q * q);
        var power = window * window / (dist2 + 0.9);
        if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        if (power < 0.0005) { continue; }
        var layer = u32(l.extra.y);
        if (layer > 0u) {
            layer -= 1u;
            if (l.color_kind.w < 0.5) {
                let a = abs(dir);
                if (a.x >= a.y && a.x >= a.z) { layer += select(1u, 0u, dir.x < 0.0); }
                else if (a.y >= a.z) { layer += select(3u, 2u, dir.y < 0.0); }
                else { layer += select(5u, 4u, dir.z < 0.0); }
            }
            power *= arrives(layer, d.world + dir * min(0.25, sqrt(dist2) * 0.4), 0.05, turn);
        }
        // Light wraps around soft shapes, and catches the edge of what stands before it.
        let nl = saturate((dot(n, dir) + 0.45) / 1.45);
        let rim = pow(edge, 1.3) * saturate(dot(n, dir) * 1.4) * 1.6;
        lamps += l.color_kind.rgb * power * (paint * (nl + rim) / PI + c.a * 0.012 * rim);
        if (hairy) {
            let s = dot(along, normalize(dir + to_cam));
            lamps += l.color_kind.rgb * power * c.a * (0.012 + paint * 0.12) * pow(sqrt(max(1.0 - s * s, 0.0)), 90.0) * nl;
        }
    }
    // Never burnt out, however close a lamp is.
    lamps /= 1.0 + 0.9 * max(lamps.r, max(lamps.g, lamps.b));
    return paint * mix(vec3(1.0), day, much) * frame.drawn.rgb + more * much * frame.drawn.rgb + lamps * much;
}

@fragment fn fs_shadow(d: D) {
    let a = textureSample(sheet, sheet_sampler, d.uv).a;
    if (d.kind.x >= 2u) { if (abs(d.uv.y) > d.more.w) { discard; } }
    else if (a < 0.5 || d.more.y > 0.0) { discard; }
}

fn step_up(v: f32) -> f32 { return step(0.004, v); }

@fragment fn fs(d: D) -> @location(0) vec4<f32> {
    let across = max(fwidth(d.uv.y), 1e-4);
    let lengthwise = max(fwidth(d.uv.x), 0.0005);
    let wx = dpdx(d.world); let wy = dpdy(d.world);
    let ux = dpdx(d.uv); let uy = dpdy(d.uv);
    let lean = textureSample(relief, sheet_sampler, d.uv);
    var at = d.uv;
    if (d.kind.x == 0u && d.more.w != 0.0) {
        // Water: small waves run through the picture.
        let time = eye.cam.w;
        let y = d.world.y * 9.0;
        at.x += d.more.w * (sin(y * 2.3 + time * 1.7 + d.world.x * 0.7) + 0.6 * sin(y * 5.1 - time * 2.3)) / f32(textureDimensions(sheet).x);
    }
    let picture = textureSample(sheet, sheet_sampler, at);
    var c = picture;
    if (d.kind.x >= 2u) { c = hair(d, across, lengthwise); }
    else if (d.kind.x == 0u) { c = vec4(c.rgb * (1.0 + d.more.x), c.a); }
    if (c.a < 0.002) { discard; }
    c = vec4(c.rgb * d.tint.rgb * d.tint.w, c.a);
    let flat_light = d.kind.x == 0u && d.more.y > 0.0;
    let near = 1.0 - smoothstep(35.0, 80.0, distance(d.world, eye.cam.xyz));
    let much = min(frame.drawn.w, 2.0) * near;
    let own = select(0.0, saturate(d.more.x * 3.0), d.kind.x == 0u);
    if (c.a < 0.004) { c = vec4(0.0); }
    else if (flat_light || much <= 0.0) { c = vec4(c.rgb * mix(frame.drawn.rgb, vec3(1.0), own), c.a); }
    else {
        var face = normalize(cross(wx, wy));
        if (dot(face, eye.cam.xyz - d.world) < 0.0) { face = -face; }
        // Which way the picture's own right and down point in the world, however it is turned, bent or mirrored.
        let across_way = normalize(wx * ux.x + wy * uy.x + vec3(1e-9, 0.0, 0.0));
        let down_way = normalize(wx * ux.y + wy * uy.y + vec3(0.0, -1e-9, 0.0));
        var n = face; var along = down_way;
        if (d.kind.x >= 2u) {
            let u = clamp(d.uv.y / max(d.more.w, 0.05), -1.0, 1.0) * 0.75;
            let way = normalize(d.side + vec3(1e-9, 0.0, 0.0));
            n = normalize(way * u + face * sqrt(1.0 - u * u));
            along = normalize(cross(face, way));
        } else {
            let xy = (lean.xy - 0.50196 * lean.a) / max(lean.a, 0.01) * 2.0;
            n = normalize(across_way * xy.x + down_way * xy.y + face * sqrt(max(1.0 - dot(xy, xy), 0.02)));
        }
        c = vec4(mix(shine_on(c, d, n, face, along, much), c.rgb, own), c.a);
    }
    // What shines by itself stands out more, the darker it is around it.
    c = vec4(c.rgb * (1.0 + own * 1.1 * (1.0 - max(frame.drawn.r, max(frame.drawn.g, frame.drawn.b)))), c.a);
    if (d.kind.x == 0u && d.more.y > 0.0) {
        let own = eye.cam.w * 2.1 + floor(d.world.x * 1.3) * 1.7;
        let now = 1.0 - d.more.z * (0.5 + 0.5 * sin(own) * sin(own * 1.7 + 1.0));
        return vec4(c.rgb * d.more.y * now, 0.0);
    }
    if (frame.mist.w > 0.0) {
        // Dusty air lies near the ground, behind the place where the figures are. The tops of far things always stay in sight.
        let thick = frame.mist.w * (0.35 + exp(-max(d.world.y, 0.0) * 0.45));
        let air = min(1.0 - exp(-thick * max(distance(d.world, eye.cam.xyz) - 5.0, 0.0)), 0.7) * (1.0 - own);
        c = vec4(mix(c.rgb, frame.mist.rgb * c.a, air), c.a);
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
