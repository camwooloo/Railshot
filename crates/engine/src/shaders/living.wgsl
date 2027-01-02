// Surfaces that move and shine by themselves: skins of weapons, and charms. This stands in `fs` of `scene.wgsl` at the end of its
// surface, in a shader of its own, so that scenes without such things never run it. Every layer lays one pattern over the colours below.
// `living.rs` has the same list of kinds, and writes what is in `skin.live`.
//HELPERS
fn hash3(p: vec3<f32>) -> f32 {
    var v = vec3<u32>(vec3<i32>(floor(p)) + 65536) * vec3(1597334677u, 3812015801u, 2798796415u);
    let n = (v.x ^ v.y ^ v.z) * 1597334677u;
    return f32((n ^ (n >> 15u)) & 0xffffffu) / 16777215.0;
}
fn noise3(p: vec3<f32>) -> f32 {
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x = vec2(0.0, 1.0);
    return mix(
        mix(mix(hash3(p), hash3(p + x.yxx), u.x), mix(hash3(p + x.xyx), hash3(p + x.yyx), u.x), u.y),
        mix(mix(hash3(p + x.xxy), hash3(p + x.yxy), u.x), mix(hash3(p + x.xyy), hash3(p + x.yyy), u.x), u.y), u.z);
}
fn cloud3(p0: vec3<f32>) -> f32 {
    var p = p0; var sum = 0.0; var amp = 0.533;
    for (var i = 0; i < 4; i++) {
        sum += amp * noise3(p);
        p = mat3x3(0.0, 1.6, 1.2, -1.6, 0.72, -0.96, -1.2, -0.96, 1.28) * p + 3.1;
        amp *= 0.5;
    }
    return sum;
}
/// The nearest and the second nearest point of a scattered lattice, and a number for the nearest.
fn cells3(p: vec3<f32>) -> vec3<f32> {
    let i = floor(p); let f = p - i;
    var best = vec3(9.0, 9.0, 0.0);
    for (var k = 0; k < 27; k++) {
        let g = vec3(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0;
        let c = i + g + 0.5;
        let d = g + vec3(hash3(c), hash3(c + 17.0), hash3(c + 41.0)) - f;
        let l = dot(d, d);
        if (l < best.x) { best = vec3(l, best.x, hash3(c + 71.0)); } else if (l < best.y) { best.y = l; }
    }
    return vec3(sqrt(best.xy), best.z);
}
/// Six-sided tiles: how far from the edge, and the middle of the tile.
fn hex_at(p: vec2<f32>) -> vec3<f32> {
    let s = vec2(1.0, 1.7320508);
    let a = p - s * floor(p / s) - s * 0.5;
    let q = p - s * 0.5;
    let b = q - s * floor(q / s) - s * 0.5;
    let c = select(b, a, dot(a, a) < dot(b, b));
    let m = abs(c);
    return vec3(0.5 - max(m.x, dot(m, vec2(0.5, 0.8660254))), p - c);
}
/// How much of the pattern is here, and how far it is between its two colours.
fn pattern_at(kind: i32, place: vec3<f32>, face: vec2<f32>, along: f32, high: f32, toward: vec3<f32>, tilt: f32, scale: f32, t: f32, way: vec3<f32>, wide: f32) -> vec2<f32> {
    let p = place * 10.0 * scale;
    let q = face * 10.0 * scale;
    let go = way * t;
    switch kind {
        case 0: { // flow
            let w = cloud3(p * 0.7 + go * 0.6);
            let f = cloud3(p + go + vec3(w, -w, w) * 2.4);
            return vec2(smoothstep(0.62 - wide * 0.5, 0.70, f + 0.12), saturate(w * 1.9 - 0.45));
        }
        case 1: { // veins
            let w = cloud3(p * 0.8);
            let r = abs(2.0 * noise3(p * 1.3 + w * 2.2) - 1.0);
            let fine = abs(2.0 * noise3(p * 3.1 + w * 3.0 + 9.0) - 1.0);
            let line = max(smoothstep(0.05 + 0.25 * wide, 0.0, r), 0.7 * smoothstep(0.03 + 0.12 * wide, 0.0, fine) * smoothstep(0.5, 0.15, r));
            let beat = 0.5 + 0.5 * sin(6.2832 * (along * 1.5 - t) + w * 5.0);
            return vec2(line * (0.35 + 0.65 * beat), saturate(line * 1.3 - 0.35));
        }
        case 2: { // stars, which lie below the surface
            var sum = 0.0; var hue = 0.0;
            for (var i = 0; i < 4; i++) {
                let deep = 0.3 + f32(i) * 0.5;
                let g = (p - toward * deep / max(tilt, 0.3) + go * 0.25 / (1.0 + f32(i))) * (1.6 + f32(i) * 0.8);
                let c = floor(g) + 0.5;
                let at = vec3(hash3(c), hash3(c + 13.0), hash3(c + 29.0)) * 0.6 + 0.2;
                let size = 0.05 + 0.13 * wide * hash3(c + 51.0);
                let d = length(g - floor(g) - at);
                let s = smoothstep(size, size * 0.15, d) * step(0.45, hash3(c + 91.0)) * (0.55 + 0.45 * sin(t * 9.0 * hash3(c + 7.0) + hash3(c) * 40.0));
                sum += s / (1.0 + f32(i) * 0.35); hue += s * hash3(c + 3.0);
            }
            return vec2(saturate(sum), saturate(hue));
        }
        case 3: { // plates
            let h = hex_at(q * 2.0);
            let id = hash2(h.yz * 7.0 + 300.0);
            let wave = smoothstep(0.35, 0.0, abs(fract(along * 0.6 - t * 0.5 + id * 0.18) - 0.5) * 2.0 - 0.1);
            return vec2(max(smoothstep(0.04 + 0.12 * wide, 0.02, h.x), wave * 0.75 * smoothstep(0.03, 0.09, h.x)), id);
        }
        case 4: { // shift, by the angle it is looked at from
            let f = 1.0 - tilt;
            return vec2(1.0, 0.5 + 0.5 * cos(6.2832 * (f * 1.6 + cloud3(p * 0.4) * 0.8 * (0.3 + wide) + t * 0.3)));
        }
        case 5: { // wave, which runs from the grip to the muzzle
            let d = fract(along * 0.5 * scale - t * 0.5 + 0.04 * sin(high * 9.0));
            let m = smoothstep(1.0 - 0.35 * wide - 0.1, 1.0, d) + smoothstep(0.06, 0.0, d);
            return vec2(saturate(m), d);
        }
        case 6: { // circuit
            let c = floor(q * 2.0); let f = fract(q * 2.0) - 0.5;
            let r = hash2(c + 500.0);
            var d = select(abs(f.x), abs(f.y), r < 0.5);
            var run = select(q.y, q.x, r < 0.5);
            if (r > 0.82) { d = abs(length(f) - 0.25); run = atan2(f.y, f.x) * 0.3; }
            let line = smoothstep(0.03 + 0.1 * wide, 0.01, d) * step(0.18, hash2(c + 900.0));
            let spark = smoothstep(0.75, 1.0, fract(run * 0.35 - t + r * 7.0));
            return vec2(line * (0.25 + 0.75 * spark), spark);
        }
        case 7: { // fire, which climbs
            let f = cloud3(p * vec3(1.0, 0.6, 1.0) - vec3(way.x * t, t * 1.6, 0.0));
            let k = f * 1.5 - high * (1.5 - wide);
            return vec2(smoothstep(0.12, 0.5, k), smoothstep(0.3, 0.9, k));
        }
        case 8: { // crystal
            let c = cells3(p * 1.2);
            let glint = pow(saturate(0.5 + 0.5 * sin(c.z * 40.0 + tilt * 14.0 + t * 2.0)), 6.0);
            return vec2(max(smoothstep(0.02 + 0.14 * wide, 0.0, c.y - c.x), glint * 0.65), c.z);
        }
        case 9: { // stripes
            let s = dot(place * 10.0 * scale, normalize(way + vec3(1e-4, 0.0, 0.0))) * 1.0 - t;
            let d = abs(fract(s) - 0.5) * 2.0; let e = fwidth(s) * 2.0;
            return vec2(smoothstep(1.0 - wide - e, 1.0 - wide + e, d), 0.5 + 0.5 * sin(floor(s) * 2.4));
        }
        case 10: { // camo
            let a = noise3(p * 0.9 + go) * 0.7 + noise3(p * 2.3 + 20.0 + go) * 0.3;
            let b = noise3(p * 1.1 + 50.0 - go) * 0.7 + noise3(p * 2.9 + 80.0) * 0.3;
            let e = fwidth(a) + 0.004;
            let one = smoothstep(0.5 - e, 0.5 + e, a + wide * 0.3 - 0.15); let two = smoothstep(0.56 - e, 0.56 + e, b + wide * 0.3 - 0.15);
            return vec2(max(one, two), two);
        }
        case 11: { // marble
            let w = cloud3(p * 0.8 + go * 0.2);
            let m = abs(sin(dot(p, vec3(0.8, 1.3, 0.5)) * 1.1 + w * 9.0 + go.x));
            let n = abs(sin(dot(p, vec3(-0.9, 0.7, 1.1)) * 2.3 + w * 13.0));
            let wider = smoothstep(0.06 + 0.3 * wide, 0.0, m) * (0.6 + 0.4 * smoothstep(0.35, 0.6, w));
            return vec2(max(wider, 0.65 * smoothstep(0.03 + 0.12 * wide, 0.0, n)), w);
        }
        case 12: { // fade, from one end to the other
            return vec2(smoothstep(0.5 - wide * 0.5, 0.5 + wide * 0.5 + 0.001, mix(along, high, saturate(way.y)) * scale + 0.06 * sin(t + high * 4.0)), 0.5);
        }
        case 13: { // scales, as of a fish
            let g = q * vec2(1.7, 2.2); var near = 9.0; var id = 0.0;
            for (var i = 2; i >= 0; i--) {
                let row = floor(g.y) + f32(i) - 1.0;
                let x = g.x + 0.5 * (row - 2.0 * floor(row * 0.5));
                let d = length(vec2(fract(x) - 0.5, (g.y - row) * 0.62));
                if (d < 0.62) { near = d; id = hash2(vec2(floor(x), row) + 400.0); }
            }
            let rim = smoothstep(0.62 - 0.05 - 0.15 * wide, 0.60, near);
            let shimmer = pow(saturate(0.5 + 0.5 * sin(along * 9.0 - t * 4.0 + id * 2.5)), 4.0);
            return vec2(saturate(rim + shimmer * 0.55), id);
        }
        case 14: { // dots, in rows
            let r = mat2x2(0.7071, -0.7071, 0.7071, 0.7071) * q * 2.4;
            let d = length(fract(r) - 0.5); let e = fwidth(d) + 0.01;
            let size = wide * 0.6 * (0.25 + 0.75 * (0.5 + 0.5 * sin(along * 5.0 + high * 2.0 - t * 2.0)));
            return vec2(smoothstep(size + e, size - e, d), hash2(floor(r) + 700.0));
        }
        default: { return vec2(0.0); }
    }
}
//BODY
    {
        let slot = i32((v.color & 1u) | ((v.color >> 7u) & 2u) | ((v.color >> 14u) & 4u));
        // Measured as on the bench: ahead, up and to the right side.
        let place = vec3(v.local.z, v.local.y, -v.local.x) + skin.live[0].xyz;
        let ends = skin.live[1];
        let along = (place.x - ends.x) / max(ends.y - ends.x, 0.001);
        let high = saturate((place.y - ends.z) / max(ends.w - ends.z, 0.001));
        let back = vec4(-o.rot.xyz, o.rot.w);
        let see = rotate(back, normalize(eye.cam.xyz - v.world));
        let flat_n = rotate(back, ng);
        let m3 = abs(flat_n);
        // Patterns with straight lines lie flat on the side that looks most this way.
        let face = select(select(place.zy, place.xz, m3.y > m3.x && m3.y > m3.z), place.xy, m3.x >= m3.y && m3.x >= m3.z);
        let tilt = saturate(dot(see, flat_n));
        let toward = vec3(see.z, see.y, -see.x);
        let moment = o.tag.w;
        let shown = select(1.0, f32((moment >> 16u) & 255u) / 255.0, moment != 0u);
        let flash = select(0.0, f32((moment >> 8u) & 255u) / 255.0 * 4.0, moment != 0u);
        var on = 1.0; var front = 0.0;
        if (shown < 0.999) {
            let at = along + (noise3(place * 60.0) - 0.5) * 0.14 - (shown * 1.3 - 0.15);
            on = smoothstep(0.02, -0.02, at);
            front = smoothstep(0.035, 0.0, abs(at));
        }
        if (skin.live[0].w > 50.0) {
            // A sculpt: its depth, creases and wear come from pictures, its colours from the paints.
            let tint = textureSampleBias(skin_color, skin_samp, v.uv, frame.shift.z);
            let fine = textureSampleBias(skin_fine, skin_samp, v.uv, frame.shift.z);
            let marks = textureSampleBias(skin_extra, skin_samp, v.uv, frame.shift.z);
            albedo = unpack(v.color) * tint.rgb * 2.0;
            // Ahead, up and to the right. The left half is the mirror image of the right one.
            let d = fine.xyz * 2.0 - 1.0;
            n = normalize(rotate(o.rot, vec3(-d.z * select(1.0, -1.0, place.z < 0.0), d.y, d.x)));
            b = vec4(0.5, 0.5, fine.w, marks.w);
            if (slot < 5) {
                mat.y = mix(mat.y, skin.live[2 + slot].x, skin.live[2 + slot].w);
                shine += skin.live[9].rgb * marks.b * 4.0 * (1.0 + flash);
            }
            albedo = mix(mix(albedo, vec3(0.50, 0.51, 0.53), marks.r), skin.live[8].rgb, marks.g);
            mat.y = max(mat.y, max(marks.r, marks.g));
            b.z = mix(mix(b.z, 0.32, marks.r), 0.26, marks.g);
        } else if (slot < 6) {
            let own = skin.live[2 + slot];
            mat.y = mix(mat.y, own.x, own.w);
            b.z = mix(b.z, own.y, own.w);
        }
        for (var i = 0; i < 4; i++) {
            let at = 10 + i * 5;
            let l0 = skin.live[at]; let l1 = skin.live[at + 1]; let l2 = skin.live[at + 2]; let l3 = skin.live[at + 3]; let l4 = skin.live[at + 4];
            if (((u32(l0.y) >> u32(slot)) & 1u) == 0u) { continue; }
            var k = vec2(0.0);
            if (l0.x > 14.5) {
                // The narrow outer edges.
                k = vec2(f32((v.color >> 29u) == 5u), 0.5 + 0.5 * sin(along * 6.0 - eye.cam.w * l0.w * 3.0));
            } else {
                k = pattern_at(i32(l0.x), place, face, along, high, toward, tilt, l0.z, eye.cam.w * l0.w, l3.xyz, l3.w);
            }
            let tone = mix(l1.rgb, l2.rgb, k.y);
            albedo = mix(albedo, tone, k.x * l1.w);
            shine += tone * k.x * l2.w * (1.0 + flash * l4.y) * o.scale_glow.w;
            b.z = mix(b.z, l4.z, k.x * l1.w);
            if (l4.x != 0.0) {
                // Raised or sunk, from how the pattern changes from one pixel to the next.
                let sx = dpdx(v.world); let sy = dpdy(v.world);
                let r1 = cross(sy, ng); let r2 = cross(ng, sx);
                let det = dot(sx, r1);
                let slope = sign(det) * (dpdx(k.x) * r1 + dpdy(k.x) * r2) * l4.x * 0.001;
                n = normalize(abs(det) * n - slope);
            }
        }
        if (on < 1.0) {
            albedo = mix(vec3(0.012, 0.013, 0.016), albedo, on);
            shine = shine * on;
            b.z = mix(0.35, b.z, on);
        }
        shine += skin.line.rgb * front * 2.2 * (0.4 + noise3(place * 220.0));
    }
