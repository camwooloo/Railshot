// Surfaces of our own skins, whose patterns move and shine. The patterns themselves are given by the program around this one, in two
// parts: functions, and what stands in the middle of a surface. They are written for its own shader, so what they read there has the same names here.
// This comes after `model.wgsl`.
struct Skin {
    line: vec4f,
    live: array<vec4f, 30>,
    shade: vec4f,
    ink: vec4f,
    left: vec4f,
    right: vec4f,
}
@group(2) @binding(0) var<uniform> skin: Skin;

struct Eye { cam: vec4f }
struct Scale { w: f32 }
struct Tag { w: u32 }
struct Own { tag: Tag, scale_glow: Scale }

fn unpack(c: u32) -> vec3f {
    let s = vec3f(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0;
    return select(pow((s + 0.055) / 1.055, vec3f(2.4)), s / 12.92, s <= vec3f(0.04045));
}
fn hash2(p: vec2f) -> f32 {
    var v = vec2u(vec2i(floor(p)) + 65536) * vec2u(1597334677u, 3812015801u);
    let n = (v.x ^ v.y) * 1597334677u;
    return f32((n ^ (n >> 15u)) & 0xffffffu) / 16777215.0;
}
//HELPERS

struct Worn {
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) o: vec4u,
    @location(4) k: vec4f,
    @location(5) place: vec3f,
    @location(6) shared_n: vec3f,
    @location(7) code: u32,
}

struct L {
    @builtin(position) p: vec4f,
    @location(0) w: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) local: vec3f,
    @location(4) @interpolate(flat) color: u32,
    // Where its own left, up and ahead point in the world.
    @location(5) ax: vec3f,
    @location(6) ay: vec3f,
    @location(7) az: vec3f,
}

fn joined(c: Worn) -> mat4x4f {
    return bone[c.o.x] * c.k.x + bone[c.o.y] * c.k.y + bone[c.o.z] * c.k.z + bone[c.o.w] * c.k.w;
}

@vertex fn vs_living(c: Worn) -> L {
    let m = joined(c);
    var r: L;
    r.w = (m * vec4f(c.p, 1)).xyz;
    r.n = (m * vec4f(c.n, 0)).xyz;
    r.uv = c.uv;
    r.p = vec4f(r.w, 1) * q.vp;
    r.local = c.place;
    r.color = c.code;
    r.ax = normalize(-m[1].xyz);
    r.ay = normalize(m[2].xyz);
    r.az = normalize(m[0].xyz);
    return r;
}

struct Seen { world: vec3f, local: vec3f, uv: vec2f, color: u32 }

@fragment fn ps_living(i: L) -> @location(0) vec4f {
    let v = Seen(i.w * 0.01, i.local, i.uv, i.color);
    let eye = Eye(vec4f(q.eye.xyz * 0.01, q.eye.w));
    let o = Own(Tag(u32(skin.line.w)), Scale(1.0));
    let axes = mat3x3f(i.ax, i.ay, i.az);
    let ng = normalize(i.n);
    var n = ng;
    var albedo = paint.tint.rgb;
    var b = vec4f(0.5, 0.5, 0.55, 1.0);
    var mat = vec4f(0.0);
    var shine = vec3f(0);
    let sculpted = skin.live[0].w > 50.0;
    if (!sculpted) {
        if (paint.uses.x > 0) { albedo *= textureSample(t_color, s0, i.uv).rgb; }
        if (paint.uses.y > 0) {
            let g = textureSample(t_nor, s0, i.uv).xy * 2 - 1;
            let dp1 = dpdx(i.w);
            let dp2 = dpdy(i.w);
            let d1 = dpdx(i.uv);
            let d2 = dpdy(i.uv);
            let x = cross(dp2, n);
            let y = cross(n, dp1);
            let T = x * d1.x + y * d2.x;
            let B = x * d1.y + y * d2.y;
            let k = max(dot(T, T), dot(B, B));
            if (k > 1e-14) { n = normalize(T * g.x / sqrt(k) + B * g.y / sqrt(k) + n * sqrt(saturate(1 - dot(g, g)))); }
        }
        if (paint.uses.z > 0) {
            let m = textureSample(t_mra, s0, i.uv);
            mat.y = m.r;
            b.z = m.g;
        }
        if (paint.tint.a < 0) { shine = albedo * 2.2; }
    }
//BODY
    let view = normalize(q.eye.xyz - i.w);
    return lit(albedo, vec3f(mat.y, b.z, 0.5), n, view, b.w, shine, false);
}

// Drawn in ink: flat colours in two steps.
@fragment fn ps_ink(i: L) -> @location(0) vec4f {
    var color = paint.tint.rgb;
    if (paint.uses.x > 0) { color *= textureSample(t_color, s0, i.uv).rgb; }
    if (paint.tint.a < 0) { return vec4f(color * 1.6, 1); }
    let n = normalize(i.n);
    // The sun, and somebody who holds a lamp over the left shoulder, so that no side of it is ever all in the shade.
    let up = normalize(vec3f(0, 0, 1) + normalize(q.eye.xyz - i.w) * 0.5);
    let key = normalize(q.sun.xyz * q.sun.w * q.light.x + up * 0.9);
    let tone = smoothstep(0.105, 0.135, dot(n, key));
    let light = q.light.y * 0.85 + q.light.x * q.sun.w * 0.45 * tone;
    return vec4f(color * mix(skin.shade.rgb, vec3f(1), tone) * light, 1);
}

struct Line {
    @builtin(position) p: vec4f,
    @location(0) @interpolate(flat) way: f32,
}

// Ink lines: the backs of a copy that is a little larger. `paint.tint`: their colour, and how far they slipped to the side in pixels of a
// screen with 1080 lines. `paint.uses`: how wide they are, and the size of the image.
@vertex fn vs_line(c: Worn) -> Line {
    let m = joined(c);
    var clip = vec4f((m * vec4f(c.p, 1)).xyz, 1) * q.vp;
    let screen = paint.uses.yz;
    let n = (vec4f(normalize((m * vec4f(c.shared_n, 0)).xyz), 0) * q.vp).xy * screen;
    let way = n / max(length(n), 1e-5);
    let unit = screen.y / 1080;
    let near = max(clip.w, 5.);
    let wide = clamp(paint.uses.x * screen.y * length(q.vp[1].xyz) / (2 * near), 0.5 * unit * saturate(1400 / near), 2.6 * unit);
    clip = vec4f(clip.xy + way * wide * 2 / screen * clip.w, clip.z * 0.9993, clip.w);
    if (paint.tint.a != 0) {
        let press = 0.75 + 0.45 * sin(c.place.z * 61 + c.place.y * 83 + sign(paint.tint.a));
        clip = vec4f(clip.x + paint.tint.a * press * unit * 2 / screen.x * clip.w, clip.y, clip.z * 0.985, clip.w);
    }
    var r: Line;
    r.p = clip;
    r.way = determinant(mat3x3f(m[0].xyz, m[1].xyz, m[2].xyz));
    return r;
}

@fragment fn ps_line(i: Line, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if (front != (i.way > 0)) { discard; }
    return vec4f(paint.tint.rgb * (q.light.y * 0.7 + 0.3), 1);
}
