// Paints every material once, at startup, into two texture arrays:
//   a: colour + glow mask      b: normal.xy, roughness, cavity
// The game then only reads textures, which is far cheaper than doing this per frame.

@group(0) @binding(0) var<uniform> layer: vec4<u32>;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4(p * 2.0 - 1.0, 0.0, 1.0), vec2(p.x, 1.0 - p.y));
}

fn hash3(p: vec3<i32>) -> vec3<f32> {
    var v = vec3<u32>(p + vec3(4096)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> vec3(16u));
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3<f32>(v & vec3(0xffffffu)) / 16777215.0;
}
fn wrap(p: vec2<i32>, n: vec2<i32>) -> vec2<i32> { return ((p % n) + n) % n; }

// All noise repeats after `n` cells, so the textures tile without seams.
fn noise(p: vec2<f32>, n: vec2<i32>, seed: i32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash3(vec3(wrap(i, n), seed)).x;
    let b = hash3(vec3(wrap(i + vec2(1, 0), n), seed)).x;
    let c = hash3(vec3(wrap(i + vec2(0, 1), n), seed)).x;
    let d = hash3(vec3(wrap(i + vec2(1, 1), n), seed)).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
fn fbm(uv: vec2<f32>, n0: vec2<i32>, octaves: i32, seed: i32) -> f32 {
    var n = n0; var sum = 0.0; var amp = 0.5;
    for (var o = 0; o < octaves; o++) {
        sum += amp * noise(uv * vec2<f32>(n), n, seed + o);
        n *= 2; amp *= 0.5;
    }
    return sum;
}

struct Cell { edge: f32, near: f32, id: vec3<f32> };
fn cells(uv: vec2<f32>, n: i32, jitter: f32, seed: i32) -> Cell {
    let p = uv * f32(n);
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    var best = 9.0; var to = vec2(0.0); var cell = vec2(0); var id = vec3(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let o = vec2(x, y);
        let h = hash3(vec3(wrap(i + o, vec2(n)), seed));
        let r = vec2<f32>(o) + 0.5 + (h.xy - 0.5) * jitter - f;
        let d = dot(r, r);
        if (d < best) { best = d; to = r; cell = o; id = h; }
    }}
    var edge = 9.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let o = cell + vec2(x, y);
        let h = hash3(vec3(wrap(i + o, vec2(n)), seed));
        let r = vec2<f32>(o) + 0.5 + (h.xy - 0.5) * jitter - f;
        let d = r - to;
        if (dot(d, d) > 0.0001) { edge = min(edge, dot(0.5 * (to + r), normalize(d))); }
    }}
    return Cell(edge, sqrt(best), id);
}

struct Surf { h: f32, color: vec3<f32>, glow: f32, rough: f32, cavity: f32 };

fn stone(uv: vec2<f32>) -> Surf {
    let warp = vec2(fbm(uv, vec2(5), 3, 50), fbm(uv, vec2(5), 3, 60)) * 0.10;
    let big = fbm(uv + warp, vec2(4, 6), 6, 1);
    let ridge = 1.0 - abs(fbm(uv + warp, vec2(5, 9), 5, 9) * 2.0 - 1.0);
    let fine = fbm(uv, vec2(48), 3, 20);
    let h = big * 0.62 + ridge * 0.26 + fine * 0.12;
    let t = smoothstep(0.38, 0.72, h);
    let warm = fbm(uv, vec2(3), 3, 33);
    let c = mix(vec3(0.016, 0.014, 0.015), mix(vec3(0.088, 0.082, 0.082), vec3(0.115, 0.092, 0.074), warm), t);
    return Surf(h * 0.050, c, 0.0, mix(0.84, 0.62, t * fine * 1.6), smoothstep(0.30, 0.62, h));
}
fn flagstone(uv: vec2<f32>) -> Surf {
    // Rows of slabs, each row shifted.
    let rows = 4.0;
    let row = floor(uv.y * rows);
    let shift = hash3(vec3(i32(row), 7, 3)).x;
    let p = vec2(fract(uv.x + shift) * 3.0, uv.y * rows);
    let id = hash3(vec3(i32(floor(p.x)), i32(row), 11));
    let f = fract(p);
    let wob = (fbm(uv, vec2(14), 4, 3) - 0.45) * 0.035;
    let e = min(min(f.x, 1.0 - f.x) * 1.33, min(f.y, 1.0 - f.y)) + wob;
    let slab = smoothstep(0.012, 0.045, e);
    let n = fbm(uv + id.xy, vec2(8), 6, 5);
    let pit = smoothstep(0.62, 0.74, fbm(uv, vec2(36), 3, 71));
    let tone = 0.75 + 0.5 * id.z;
    let c = mix(vec3(0.010, 0.009, 0.009), vec3(0.112, 0.103, 0.096) * tone * (0.55 + n), slab) * (1.0 - 0.5 * pit);
    let worn = smoothstep(0.42, 0.62, n);
    let h = slab * 0.012 + n * 0.007 - pit * 0.003 + id.x * 0.002;
    return Surf(h, c, 0.0, mix(0.74, 0.40, worn * slab), mix(0.25, 1.0, slab) * (1.0 - 0.4 * pit));
}
fn basalt(uv: vec2<f32>) -> Surf {
    let w = (vec2(fbm(uv, vec2(9), 4, 40), fbm(uv, vec2(9), 4, 45)) - 0.47) * 0.09;
    let c = cells(uv + w, 5, 0.85, 2);
    let small = cells(uv + w * 1.4, 14, 0.9, 8);
    let n = fbm(uv, vec2(12), 6, 6);
    let heat = fbm(uv, vec2(3), 3, 90);
    let width = 0.018 + 0.075 * smoothstep(0.35, 0.62, heat);
    let plate = smoothstep(width * 0.5, width * 0.5 + 0.09, c.edge);
    let hair = smoothstep(0.0, 0.05, small.edge);
    let glow = (1.0 - smoothstep(width * 0.35, width * 1.5, c.edge));
    let h = plate * 0.030 + hair * 0.005 + n * 0.012 + c.id.z * 0.006;
    let col = mix(vec3(0.020, 0.013, 0.011), vec3(0.150, 0.118, 0.098) * (0.45 + n * 1.1), plate * mix(0.45, 1.0, hair));
    return Surf(h, col, glow, mix(0.70, 0.55, n), plate * mix(0.5, 1.0, hair));
}
fn steel(uv: vec2<f32>) -> Surf {
    let brush = fbm(uv, vec2(5, 220), 2, 3);
    // Soft clouds of grime. Hard patches would look like camouflage on large parts.
    let grime = smoothstep(0.36, 0.80, fbm(uv, vec2(5), 6, 12));
    let scratchy = fbm(uv + vec2(0.0, uv.x), vec2(3, 90), 2, 31);
    let scratch = smoothstep(0.60, 0.68, scratchy) * smoothstep(0.5, 0.7, fbm(uv, vec2(6), 2, 77));
    let c = mix(vec3(0.50, 0.49, 0.47), vec3(0.085, 0.080, 0.078), grime * 0.85) * (0.82 + 0.36 * brush) + scratch * 0.12;
    return Surf(brush * 0.0009 - scratch * 0.0012 + grime * 0.001, c, 0.0, 0.31 + 0.16 * grime + 0.10 * (brush - 0.4), 1.0 - 0.25 * grime);
}
fn iron(uv: vec2<f32>) -> Surf {
    let n = fbm(uv, vec2(10), 6, 4);
    let pit = smoothstep(0.58, 0.72, fbm(uv, vec2(40), 3, 14));
    let rust = smoothstep(0.52, 0.70, fbm(uv, vec2(4), 5, 24));
    let c = mix(vec3(0.115, 0.113, 0.118) * (0.6 + 0.8 * n), vec3(0.10, 0.048, 0.024), rust * 0.6);
    return Surf(n * 0.004 - pit * 0.0025, c, 0.0, 0.40 + 0.30 * rust + 0.12 * pit, 1.0 - 0.55 * pit);
}
fn gold(uv: vec2<f32>) -> Surf {
    let d = cells(uv, 16, 0.8, 5);
    let n = fbm(uv, vec2(8), 5, 15);
    let dirt = smoothstep(0.46, 0.66, n);
    let c = mix(vec3(0.83, 0.52, 0.19), vec3(0.13, 0.062, 0.022), dirt * 0.8);
    return Surf(d.near * d.near * 0.0045, c, 0.0, 0.27 + 0.28 * dirt, 1.0 - 0.5 * dirt);
}
fn ceramic(uv: vec2<f32>) -> Surf {
    let p = uv * 2.0;
    let f = fract(p);
    let e = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
    let seam = smoothstep(0.012, 0.022, e);
    let corner = length(abs(f - 0.5) - 0.40);
    let bolt = 1.0 - smoothstep(0.026, 0.032, corner);
    let slot = bolt * (1.0 - smoothstep(0.004, 0.008, abs((f.x - f.y) - round(f.x - f.y))));
    let n = fbm(uv, vec2(7), 6, 2);
    let chip = smoothstep(0.60, 0.63, fbm(uv, vec2(22), 4, 18)) * smoothstep(0.10, 0.02, e);
    var c = mix(vec3(0.60, 0.575, 0.53), vec3(0.40, 0.36, 0.31), smoothstep(0.42, 0.68, n));
    c = mix(c, vec3(0.13, 0.12, 0.115), max(chip, bolt));
    c = mix(vec3(0.022), c, seam) * (1.0 - 0.8 * slot);
    return Surf(seam * 0.004 - chip * 0.0025 + bolt * 0.003 - slot * 0.003, c, 0.0, 0.36 + 0.22 * n + 0.2 * chip, mix(0.2, 1.0, seam) * (1.0 - 0.5 * slot));
}
fn walnut(uv: vec2<f32>) -> Surf {
    let bend = fbm(uv, vec2(2, 5), 4, 3) * 0.55;
    let ring = fract((uv.y + bend) * 7.0);
    let band = smoothstep(0.0, 0.75, ring) * (1.0 - smoothstep(0.88, 1.0, ring));
    let grain = fbm(uv + vec2(0.0, bend * 0.2), vec2(6, 150), 3, 9);
    let pore = smoothstep(0.58, 0.70, grain);
    let c = mix(vec3(0.225, 0.088, 0.036), vec3(0.070, 0.024, 0.011), band) * (0.65 + 0.75 * grain) * (1.0 - 0.6 * pore);
    return Surf(-pore * 0.0014 + band * 0.0008, c, 0.0, 0.46 + 0.2 * pore, 1.0 - 0.6 * pore);
}

fn polymer(uv: vec2<f32>) -> Surf {
    let peel = fbm(uv, vec2(60), 3, 4);
    let scuff = smoothstep(0.42, 0.86, fbm(uv, vec2(5), 6, 44));
    return Surf(peel * 0.0012, vec3(0.52 + 0.08 * (peel - 0.45)) * (1.0 - 0.10 * scuff), 0.0, 0.42 + 0.14 * scuff, 1.0 - 0.15 * scuff);
}

fn plaster(uv: vec2<f32>) -> Surf {
    let trowel = fbm(uv + vec2(fbm(uv, vec2(4), 3, 7), 0.0) * 0.15, vec2(7, 11), 5, 21);
    let grain = fbm(uv, vec2(110), 3, 31);
    let stain = smoothstep(0.50, 0.75, fbm(uv, vec2(3), 5, 61));
    let c = vec3(0.56, 0.545, 0.51) * (0.90 + 0.16 * trowel + 0.10 * (grain - 0.45)) * (1.0 - 0.13 * stain);
    return Surf(trowel * 0.0035 + grain * 0.0010, c, 0.0, 0.80 + 0.08 * grain, 0.90 + 0.10 * grain);
}

fn cobblestone(uv: vec2<f32>) -> Surf {
    let w = (vec2(fbm(uv, vec2(16), 3, 5), fbm(uv, vec2(16), 3, 15)) - 0.44) * 0.03;
    let c = cells(uv + w, 13, 0.55, 4);
    let dome = smoothstep(0.02, 0.30, c.edge);
    let n = fbm(uv + c.id.xy, vec2(22), 5, 25);
    let grit = fbm(uv, vec2(90), 3, 35);
    let moss = smoothstep(0.50, 0.68, fbm(uv, vec2(4), 5, 47)) * (1.0 - dome);
    var stone = mix(vec3(0.15, 0.145, 0.14), vec3(0.27, 0.235, 0.20), c.id.x) * (0.60 + 0.35 * c.id.y + 0.55 * n);
    stone = mix(vec3(0.045, 0.038, 0.030) * (0.7 + grit), stone, smoothstep(0.02, 0.09, c.edge));
    stone = mix(stone, vec3(0.045, 0.075, 0.022) * (0.6 + grit), moss * 0.85);
    return Surf((sqrt(dome) * 0.030 + n * 0.006 + c.id.z * 0.004) , stone, 0.0, mix(0.88, 0.50, dome * (0.6 + 0.5 * n)), mix(0.25, 1.0, dome));
}
fn bricks(uv: vec2<f32>) -> Surf {
    let rows = 16.0;
    let wob = (vec2(fbm(uv, vec2(30), 3, 3), fbm(uv, vec2(30), 3, 13)) - 0.44) * 0.012;
    let q = uv + wob;
    let row = floor(q.y * rows);
    let p = vec2(q.x * 6.0 + 0.5 * (row % 2.0), q.y * rows);
    let id = hash3(vec3(wrap(vec2<i32>(floor(p)), vec2(6, 16)), 31));
    let f = fract(p);
    let e = min(min(f.x, 1.0 - f.x) * 2.6, min(f.y, 1.0 - f.y));
    let face = smoothstep(0.05, 0.14, e);
    let n = fbm(uv + id.xy, vec2(26), 5, 23);
    let chip = smoothstep(0.60, 0.72, fbm(uv, vec2(40), 3, 53));
    let burnt = smoothstep(0.80, 0.95, id.z);
    var c = mix(vec3(0.30, 0.105, 0.060), vec3(0.42, 0.20, 0.115), id.x) * (0.62 + 0.75 * n);
    c = mix(c, vec3(0.10, 0.06, 0.055), burnt * 0.7);
    c = mix(vec3(0.33, 0.31, 0.27) * (0.65 + 0.7 * n), c, face * (1.0 - 0.5 * chip));
    return Surf(face * 0.010 + n * 0.004 - chip * 0.002 + id.y * 0.002, c, 0.0, mix(0.92, 0.74, face), mix(0.55, 1.0, face));
}
fn roof_tiles(uv: vec2<f32>) -> Surf {
    // Rows of rounded clay tiles, each lying on the next. Down the roof is towards lower v.
    let rows = 8.0;
    let y = (1.0 - uv.y) * rows;
    let row = floor(y);
    let p = vec2(uv.x * 9.0 + 0.5 * (row % 2.0), y);
    let id = hash3(vec3(wrap(vec2<i32>(floor(p)), vec2(9, 8)), 61));
    let f = fract(p);
    let x = f.x * 2.0 - 1.0;
    let end = 0.94 - 0.16 * x * x;
    let on = 1.0 - smoothstep(end - 0.02, end + 0.02, f.y);
    let gap = smoothstep(0.0, 0.07, 1.0 - abs(x));
    let n = fbm(uv + id.xy, vec2(20), 5, 27);
    let lichen = smoothstep(0.60, 0.70, fbm(uv, vec2(14), 4, 37)) * smoothstep(0.45, 0.6, fbm(uv, vec2(3), 3, 87));
    var c = mix(vec3(0.27, 0.085, 0.045), vec3(0.42, 0.175, 0.09), id.x) * (0.55 + 0.45 * id.y + 0.55 * n);
    c = mix(c, vec3(0.26, 0.26, 0.19), lichen * 0.6) * mix(0.30, 1.0, on * gap);
    let h = on * (f.y * 0.022 + 0.010) + (1.0 - x * x) * 0.010 + n * 0.003 + id.z * 0.003;
    return Surf(h * mix(0.6, 1.0, gap), c, 0.0, 0.72 + 0.12 * n, mix(0.25, 1.0, on * gap));
}
fn grass(uv: vec2<f32>) -> Surf {
    // Short blades that lie in all directions, seen from above.
    var h = 0.0; var tone = 0.0;
    for (var k = 0; k < 7; k++) {
        let n = 34 + k * 9;
        let p = uv * f32(n);
        let i = vec2<i32>(floor(p));
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            let o = vec2(x, y);
            let r = hash3(vec3(wrap(i + o, vec2(n)), 200 + k));
            let d = p - vec2<f32>(i + o) - r.xy;
            let a = r.z * 6.2832;
            let u = vec2(cos(a), sin(a));
            let along = dot(d, u); let across = abs(dot(d, vec2(-u.y, u.x)) + along * along * 0.25);
            let blade = (1.0 - smoothstep(0.03, 0.10 * (1.0 - abs(along)), across)) * step(abs(along), 0.95);
            let height = blade * (0.35 + 0.09 * f32(k)) * (0.75 + 0.25 * along);
            if (height > h) { h = height; tone = fract(r.x * 7.0 + r.y * 3.0); }
        }}
    }
    let patchy = fbm(uv, vec2(3), 5, 71);
    let soil = vec3(0.050, 0.036, 0.020);
    var c = mix(vec3(0.040, 0.095, 0.014), vec3(0.150, 0.200, 0.045), tone * 0.7 + patchy * 0.3);
    c = mix(c, vec3(0.24, 0.21, 0.09), smoothstep(0.86, 1.0, tone));
    c = mix(soil, c * (0.45 + 0.9 * h), smoothstep(0.0, 0.30, h));
    return Surf(h * 0.016, c, 0.0, 0.78, 0.30 + 0.75 * h);
}

fn surface(uv: vec2<f32>) -> Surf {
    switch layer.x {
        case 0u: { return stone(uv); }
        case 1u: { return flagstone(uv); }
        case 2u: { return basalt(uv); }
        case 3u: { return steel(uv); }
        case 4u: { return iron(uv); }
        case 5u: { return gold(uv); }
        case 6u: { return ceramic(uv); }
        case 7u: { return walnut(uv); }
        case 8u: { return polymer(uv); }
        case 9u: { return Surf(0.0, vec3(0.6), 0.0, 0.5, 1.0); }
        case 10u: { return plaster(uv); }
        case 12u: { return cobblestone(uv); }
        case 13u: { return bricks(uv); }
        case 14u: { return roof_tiles(uv); }
        case 15u: { return grass(uv); }
        default: { return Surf(0.0, vec3(0.6), 0.0, 0.35, 1.0); }
    }
}

struct Out { @location(0) a: vec4<f32>, @location(1) b: vec4<f32> };

@fragment fn fs(v: V) -> Out {
    let e = 1.0 / f32(layer.y);
    let s = surface(v.uv);
    let dx = (surface(v.uv + vec2(e, 0.0)).h - s.h) / e;
    let dy = (surface(v.uv + vec2(0.0, e)).h - s.h) / e;
    let n = normalize(vec3(-dx, -dy, 1.0));
    return Out(vec4(s.color, s.glow), vec4(n.xy * 0.5 + 0.5, clamp(s.rough, 0.14, 0.85), s.cavity));
}

// Each smaller mip level is a filtered copy of the one above it.
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@fragment fn fs_mip(v: V) -> @location(0) vec4<f32> { return textureSampleLevel(src, samp, v.uv, 0.0); }
