// The scenery follows the versions VALORANT compiles for "Material Quality: Low": color, baked light and shadow, without relief,
// roughness or reflections.
// light: sun, ambient, study in w; exposure enters in the final step; eye.w: Light::open; indirect.w: seconds since the start
struct Frame {
    vp: mat4x4f,  // row by row: a place goes on its left
    vps: mat4x4f,
    eye: vec4f,
    sun: vec4f,
    sun_color: vec4f,
    light: vec4f,
    indirect: vec4f,
    nv0: vec4f,
    nv1: vec4f,
    nv2: vec4f,
    bend: vec4f,  // what is near the camera moves away from it; w: of this piece
    bend_up: vec4f,
}

// uses: color, normal, mra, cutout; ao.w: glow; tint.w: blend power; xn, except in the effects: Low Brightness, Metallic, -, AO
struct Material {
    tint: vec4f,
    tint2: vec4f,
    ao: vec4f,
    uses: vec4f,
    uses2: vec4f,
    op: vec4i,
    xm: vec4f,
    xn: vec4f,
    xa: vec4f,
    xb: vec4f,
    xl: vec4f,
}

struct Piece {
    a: vec4f,
    b: vec4f,
    c: vec4f,
    light_uv: vec4f,
    e0: vec4f,
    s0: vec4f,
    e1: vec4f,
    s1: vec4f,
    colors: i32,
    light: i32,
    ao: i32,
    glow: i32,
    layers: i32,
    mirrored: i32,
    none0: i32,
    none1: i32,
    lo: vec4f,
    hi: vec4f,
}

const NO_COLORS = i32(-2147483647 - 1);

@group(0) @binding(0) var<uniform> q: Frame;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read> colors: array<u32>;
@group(0) @binding(3) var t_shadow: texture_depth_2d;
@group(0) @binding(4) var s_game: sampler;
@group(0) @binding(5) var s_edge: sampler;
@group(0) @binding(6) var s_shadow: sampler_comparison;
@group(0) @binding(7) var<storage, read> layers: array<vec4f>;  // three for each corner
@group(1) @binding(0) var<uniform> m: Material;
@group(1) @binding(1) var t_color: texture_2d<f32>;
@group(1) @binding(2) var t_normal: texture_2d<f32>;
@group(1) @binding(3) var t_mra: texture_2d<f32>;
@group(1) @binding(4) var t_color2: texture_2d<f32>;
@group(2) @binding(0) var t_light: texture_2d<f32>;
@group(2) @binding(1) var t_ao: texture_2d<f32>;
@group(3) @binding(0) var t_depth: texture_depth_2d;

struct Corner {
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) l: vec2f,
    @location(4) id: u32,
    @builtin(vertex_index) v: u32,
}

struct V {
    @invariant @builtin(position) p: vec4f,
    @location(0) w: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) l: vec2f,
    @location(4) color: vec4f,
    @location(5) @interpolate(flat) id: u32,
    @location(6) uv1: vec2f,
    @location(7) uv23: vec4f,
    @location(8) tangent: vec4f,  // w: the side of the other one
}

const GRAY = vec3f(.3, .59, .11);

fn has(bits: i32) -> bool { return (m.op.x & bits) != 0; }

fn world(e: Piece, v: vec3f) -> vec3f {
    let p = vec4f(v, 1);
    return vec3f(dot(e.a, p), dot(e.b, p), dot(e.c, p));
}

// The place in the world, with the rope that one holds moved out of the way.
fn stands(c: Corner) -> vec3f {
    let w = world(pieces[c.id], c.p);
    if i32(c.id) != i32(q.bend.w) { return w; }
    let away = w - q.eye.xyz;
    let along = dot(away, q.bend_up.xyz);
    return w + q.bend.xyz * saturate(min(1 - length(away - along * q.bend_up.xyz) / 30, 1 - abs(along) / 100));
}

fn corner(c: Corner) -> V {
    let e = pieces[c.id];
    var o: V;
    o.w = stands(c);
    o.uv = c.uv;
    o.p = vec4f(o.w, 1) * q.vp;
    o.id = c.id;
    o.l = c.l * e.light_uv.xy + e.light_uv.zw;
    o.color = vec4f(1);
    if e.colors != NO_COLORS { o.color = unpack4x8unorm(colors[e.colors + i32(c.v)]); }
    let x = vec3f(e.a.x, e.b.x, e.c.x);
    let y = vec3f(e.a.y, e.b.y, e.c.y);
    let z = vec3f(e.a.z, e.b.z, e.c.z);
    let d = select(1., -1., dot(cross(x, y), z) < 0);  // cofactors: correct normal with scale and mirroring
    o.n = d * (cross(y, z) * c.n.x + cross(z, x) * c.n.y + cross(x, y) * c.n.z);
    if e.layers != NO_COLORS {
        let at = e.layers + i32(c.v) * 3;
        let a = layers[at];
        let b = layers[at + 1];
        let t = layers[at + 2];
        o.uv1 = a.xy;
        o.uv23 = vec4f(a.zw, b.xy);
        o.tangent = vec4f(normalize(x * t.x + y * t.y + z * t.z), t.w * d);
    }
    return o;
}

@vertex fn vs(c: Corner) -> V { return corner(c); }

// Only the depth, for what has no holes.
@vertex fn vs_depth(c: Corner) -> @invariant @builtin(position) vec4f {
    return vec4f(stands(c), 1) * q.vp;
}

fn shadow(w: vec3f, n: vec3f) -> f32 {
    let p = vec4f(w + n * 6, 1) * q.vps;
    let uv = p.xy * vec2f(.5, -.5) + .5;
    if any(uv != saturate(uv)) { return 1; }
    var r = 0.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            r += textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2f(f32(x), f32(y)) / 8192, p.z - .0004);
        }
    }
    return r / 9;
}

// The game's height fog. It does not have the glow around the sun that the file asks for: the programs leave it out.
fn fog(c: vec3f, w: vec3f) -> vec3f {
    let r = w - q.eye.xyz;
    let d = length(r);
    let rest = d - q.nv0.w;
    if q.nv0.x <= 0 || rest <= 0 { return c; }
    let ex = q.nv0.w / d;
    let k = max(-127., q.nv0.y * r.z * (1 - ex));
    let den = q.nv0.x * exp2(-q.nv0.y * (q.eye.z + r.z * ex - q.nv0.z));
    let thin = select(.693147 - .240227 * k, (1 - exp2(-k)) / k, abs(k) > .01);
    let t = max(saturate(exp2(-den * rest * thin)), 1 - q.nv1.w);
    return c * t + q.nv1.rgb * (1 - t);
}

fn weight(va: f32, ta: f32, k: f32, p: f32) -> f32 {
    let x = select(ta * k, va * (1 + ta * k), has(4));
    if x <= 0 { return 0; }
    return min(1, pow(x, p));
}

// Baked map light: color in LogLUV in the top half of the texture. The bottom half has its direction, which Low does not use.
fn baked_light(e: Piece, uv: vec2f) -> vec3f {
    let a = textureSample(t_light, s_edge, uv * vec2f(1, .5));
    return max(vec3f(0), (exp2(a.w * e.e0.w + e.s0.w) - .01858136) * (a.rgb * a.rgb * e.e0.rgb + e.s0.rgb));
}

// The light in the shade of a map that Railshot made, in layers next to each other in one picture, as roots.
fn air_light(w: vec3f, n: vec3f) -> vec3f {
    let room = m.xb.xyz;
    let c = clamp((w - m.xa.xyz) * m.xa.w + n * .55, vec3f(.5), room - .5);
    let size = vec2f(textureDimensions(t_mra));
    let z = c.z - .5;
    let low = floor(z);
    let at = vec2f(low % m.xb.w, floor(low / m.xb.w)) * room.xy + c.xy;
    let up = min(low + 1, room.z - 1);
    let over = vec2f(up % m.xb.w, floor(up / m.xb.w)) * room.xy + c.xy;
    let l = mix(textureSampleLevel(t_mra, s_edge, at / size, 0).rgb, textureSampleLevel(t_mra, s_edge, over / size, 0).rgb, z - low);
    return l * l * 4;
}

@fragment fn ps(i: V) -> @location(0) vec4f { return plain(i); }

fn plain(i: V) -> vec4f {
    let e = pieces[i.id];
    var t = vec4f(1);
    if m.uses.x > 0 { t = textureSample(t_color, s_game, i.uv); }
    if m.uses.w == 1 && t.a - .33 < 0 { discard; }
    if has(524288) { t = vec4f(t.aaa, t.b); }  // drawing painted on the walls: the shape is in the blue
    if m.uses.w == 3 { return vec4f(fog(t.rgb, i.w), 1); }
    var n = normalize(i.n);
    let v = normalize(q.eye.xyz - i.w);
    if e.light < 0 && dot(n, v) < 0 { n = -n; }
    var color = t.rgb * m.tint.rgb;
    if has(2) {
        // layer B where the vertex alpha is high, cut by the relief in the texture alpha
        var b = vec4f(1);
        if m.uses2.x > 0 { b = textureSample(t_color2, s_game, i.uv * m.xm.w); }
        var ta = t.a;
        if has(2048) && m.uses2.x > 0 { ta = textureSample(t_color2, s_game, i.uv).a; }
        if has(16) { ta = 1 - ta; }
        let k = weight(i.color.a, ta, m.xm.x, m.tint.w);
        if has(512) { color = mix(color, select(b.rgb * m.tint2.rgb, m.tint2.rgb, has(1024)), k); }
    }
    var oc = 0.;
    if e.ao >= 0 {
        oc = textureSample(t_ao, s_edge, i.l).r;
        oc *= oc;
    }
    if has(8388608) {
        // the sea (EnvOcean_MAT): noise, foam and its bars are masks over the deep and the shallow color
        let s = q.indirect.w;
        let uv = vec2f(i.uv.x, i.uv.y + textureSample(t_color, s_game, i.uv + .05 * s).r * m.xm.x);
        var a = i.color.r * (1 + textureSample(t_color, s_game, uv * m.xm.y).rgb);
        var w = textureSample(t_normal, s_game, uv).rgb;
        a = min(pow(max(a, vec3f(1e-6)), vec3f(m.xm.z)), vec3f(1));
        w = min(pow(max(w, vec3f(1e-6)), vec3f(m.xm.w)), vec3f(1))
            * textureSample(t_mra, s_game, vec2f(2 * i.uv.x - .2 * s, i.uv.y + uv.y)).rgb * i.color.g;
        color = mix(m.tint2.rgb, m.tint.rgb, a);
        color = saturate(mix(color, m.xa.rgb, w));
    }
    var hidden = vec3f(0);
    if has(16777216) {
        // BasaltEnv_MAT: the edges cover the whole model, as its light does, and what is between the stones glows
        let near = textureSample(t_color, s_game, i.uv * m.xm.w);
        let at = (i.l - e.light_uv.zw) / max(e.light_uv.xy, vec2f(1e-6));
        color = saturate((near.rgb + textureSample(t_color2, s_game, at).rgb * near.a) * i.color.rgb);
        if oc > 0 { hidden = min(pow(oc, m.xm.z), 1) * m.ao.rgb * i.color.a; }
        oc = 0;
    }
    color = mix(color, m.ao.rgb, oc);
    if has(1) { color *= i.color.rgb; }
    color = saturate(color * m.xn.x);
    var l = vec3f(0);
    var dark = 1.;  // how much of the light is made here instead of baked
    if e.light >= 0 {
        // The sun is already baked here. The settings act by range: "ambient" on the low light and "sun" on what goes beyond it.
        l = baked_light(e, i.l);
        let y = dot(l, GRAY);
        let base = min(y, .6);
        l *= (base * q.light.y + (y - base) * q.light.x) / max(y, 1e-4) * q.indirect.rgb;
        // What nobody could see in the map was baked black, and shows when something moves the buildings: a light with open over 1 fills it.
        dark = select(0., 1 - smoothstep(.02, .45, y), q.eye.w > 1);
        if dot(n, v) < 0 { n = -n; }
    }
    if e.light < 0 && e.s0.w > 0 {
        l = e.s0.rgb * q.indirect.rgb;  // the light of the air around it
        dark = 0;
    }
    if has(134217728) {
        // Made by Railshot: the sun as it is, and in the shade what the place sees of the sky and of sunlit walls.
        let s = shadow(i.w, n);
        l = q.sun_color.rgb * saturate(dot(n, q.sun.xyz)) * s * q.light.x * 2 + air_light(i.w, n) * (1 + .15 * n.z) * q.light.y;
        dark = 0;
    }
    if dark > 0 {
        let s = shadow(i.w, n);
        var sky = mix(vec3f(.46, .42, .38), vec3f(.72, .84, 1), n.z * .5 + .5);
        if e.light >= 0 { sky *= vec3f(1.3, 1.45, 1.9); }  // as blue as the baked shade around it
        l = mix(l, q.sun_color.rgb * saturate(dot(n, q.sun.xyz)) * s * q.light.x * 2 + sky * q.light.y * .35 * q.eye.w, dark);
    }
    var c = color;  // unlit material
    if !has(262144) {
        if m.xb.w > 0 && m.xb.w <= .99 { l += saturate(m.xb.w - dot(l, GRAY)) * m.xl.rgb; }
        c = color * (1 - saturate(m.xn.y)) * l * saturate(m.xn.w);
    }
    c += hidden;
    if has(8) {
        if has(2) {
            c += t.rgb * t.a * m.ao.w;
        } else {
            // BaseEnv_MAT_V4: the alpha says where it glows; pieces that change of color bring their own
            let k = t.a * m.ao.w;
            var g = m.tint2.rgb;
            if e.glow != 0 { g = vec3f(vec3i(e.glow >> 20, e.glow >> 10, e.glow) & vec3i(1023)) / 102.3; }
            if has(1048576) { c = vec3f(0); }
            if k > 0 { c += min(pow(k, m.tint.w), 1) * g; }
        }
    }
    if q.light.w > 0 && q.light.w < 10 {
        // study views
        var d = vec3f(oc);
        if q.light.w == 1 {
            d = vec3f(1, 0, 1) * .5;
            if e.light >= 0 { d = baked_light(e, i.l) * .5; }
        } else if q.light.w == 2 { d = color; }
        else if q.light.w == 3 { d = i.color.rgb; }
        else if q.light.w == 4 { d = i.color.aaa; }
        else if q.light.w == 5 { d = t.aaa; }
        else if q.light.w == 6 { d = n * .5 + .5; }
        return vec4f(pow(saturate(d), vec3f(1 / 2.2)), 1);
    }
    var opacity = 1.;
    if m.uses.w == 2 {
        opacity = select(t.a * m.tint2.w * select(1., i.color.a, has(4)), weight(i.color.a, t.a, m.tint2.w, m.tint.w), has(2097152));
    }
    return vec4f(fog(c, i.w), opacity);
}

struct Cast {
    @builtin(position) p: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn vs_shadow(c: Corner) -> Cast {
    return Cast(vec4f(world(pieces[c.id], c.p), 1) * q.vps, c.uv);
}

@fragment fn ps_shadow(i: Cast) {
    let a = textureSample(t_color, s_game, i.uv).a;
    if m.uses.w == 1 && a - .33 < 0 { discard; }
}

// Nothing there: clears part of the shadow.
@vertex fn vs_far(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1) & 2), f32(i & 2)) * 2 - 1, 1, 1);
}

struct Sky {
    @builtin(position) p: vec4f,
    @location(0) d: vec3f,
}

@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> Sky {
    let c = vec2f(f32((i << 1) & 2), f32(i & 2)) * 2 - 1;
    let x = q.vp[0].xyz;
    let y = q.vp[1].xyz;
    return Sky(vec4f(c, 0, 1), q.vp[3].xyz + x / dot(x, x) * c.x + y / dot(y, y) * c.y);
}

@fragment fn ps_sky(i: Sky) -> @location(0) vec4f {
    let d = normalize(i.d);
    var c = mix(vec3f(.62, .74, .86), vec3f(.16, .36, .72), pow(saturate(d.z), .55));
    let s = saturate(dot(d, q.sun.xyz));
    c += q.sun_color.rgb * q.light.x * (pow(s, 1500.) * 6 + pow(s, 24.) * .12);
    return vec4f(c, 1);
}

// ---- Scene effects: light shaft, lamp glow, smoke, waterfalls and water.

fn rotate(p: vec3f, e: vec3f, a: f32) -> vec3f {
    let k = e * dot(p, e);
    let r = p - k;
    return k + r * cos(a) + cross(e, r) * sin(a);
}

fn spin(e: Piece) -> f32 {
    let d = vec2f(e.a.w, e.b.w) - q.eye.xy;
    return atan2(d.y, d.x) + m.xa.y * 6.283185;
}

@vertex fn vs_effect(k: Corner) -> V {
    var o = corner(k);
    let e = pieces[k.id];
    let c = vec3f(e.a.w, e.b.w, e.c.w);
    let kind = m.op.x & 15;
    if kind == 2 {
        o.w = c + normalize(q.eye.xyz - c) * m.xm.y
            + (normalize(q.vp[0].xyz) * (k.uv.x - .5) - normalize(q.vp[1].xyz) * (k.uv.y - .5)) * m.xm.x;
    }
    if kind == 3 && has(32) {
        let z = normalize(vec3f(e.a.z, e.b.z, e.c.z));
        let a = spin(e);
        o.w = c + rotate(o.w - c, z, a);
        o.n = rotate(o.n, z, a);
    }
    o.p = vec4f(o.w, 1) * q.vp;
    return o;
}

// Each texture of an effect repeats or stops at its edge.
fn read_color(uv: vec2f) -> vec4f {
    if has(256) { return textureSample(t_color, s_edge, uv); }
    return textureSample(t_color, s_game, uv);
}
fn read_normal(uv: vec2f) -> vec4f {
    if has(512) { return textureSample(t_normal, s_edge, uv); }
    return textureSample(t_normal, s_game, uv);
}
fn read_mra(uv: vec2f) -> vec4f {
    if has(1024) { return textureSample(t_mra, s_edge, uv); }
    return textureSample(t_mra, s_game, uv);
}
fn read_color2(uv: vec2f) -> vec4f {
    if has(2048) { return textureSample(t_color2, s_edge, uv); }
    return textureSample(t_color2, s_game, uv);
}

fn raise(b: f32, e: f32) -> f32 {
    if b <= 0 { return 0; }
    return pow(b, e);
}

@fragment fn ps_effect(i: V) -> @location(0) vec4f {
    let e = pieces[i.id];
    let kind = m.op.x & 15;
    let t = q.indirect.w;
    var a = 1.;
    var c = m.tint.rgb;
    let v = normalize(q.eye.xyz - i.w);
    let n = normalize(i.n);
    let z = textureLoad(t_depth, vec2i(i.p.xy), 0);
    let d = 5 / max(i.p.z, 1e-9);
    let behind = abs(select(1e7, 5 / z, z > 0) - d);
    let uv = i.uv;
    let xm = m.xm;
    let xn = m.xn;
    let xa = m.xa;
    if kind == 1 {
        let at = select(uv.yy, vec2f(uv.x, 1 - uv.y), has(64)) * xm.xy + xm.zw;
        a = raise(read_color(at).r, xn.x) * xn.y;
        if has(16) { a *= min(1, behind * xa.y); }
        if has(32) {
            let f = 1 - abs(dot(n, v));
            a *= raise(select(1 - pow(f, xn.z), 1, f <= 0), xn.w) * xa.x;
        }
        if has(4096) { a *= raise(i.color.a, xa.w); }
        let b = read_normal(select(uv, vec2f(1 - uv.y, uv.x), has(128))).rgb;
        c *= vec3f(raise(b.r, xa.z), raise(b.g, xa.z), raise(b.b, xa.z));
    } else if kind == 2 {
        a = raise(read_color(uv).r, xm.z) * xm.w * min(1, behind * xn.x);
        if has(16) { a *= saturate((d - xn.z) / xn.y); }
    } else if kind == 3 {
        if dot(n, v) < 0 { discard; }
        var s = t * xa.x + i.color.r * .5 + (e.a.w + e.b.w + e.c.w) * 10;
        s = fract(s / 1000) * 1000;
        let p = raise(read_color(vec2f(uv.x * .1 + s * .09, uv.y * .7)).r, xm.x)
            * read_normal(vec2f(uv.x * .420168 + .289916, uv.y * .5 + s * .2 + .25)).r;
        let f = (1 - saturate(dot(n, v))) * .96 + .04;
        a = (p - read_mra(uv * xn.xy + s * xm.yz).r * xm.w) * i.color.a * (1 - f * f) * mix(xn.z * xn.w, xn.z, i.color.r);
        if has(16) { a *= min(1, behind * xa.z); }
    } else if kind == 4 {
        if dot(n, v) < 0 { discard; }
        let s = t * xm.w;
        let h = e.c.w;
        c += (1 - c) * pow(max(uv.y, 0), 4.);
        let o = read_color(vec2f(uv.x * 3.5 - .3 * t, .2 * t)).rgb;
        let at = vec2f(.12857, (o.x + o.y + o.z) / 13 + .12857) * 2 + vec2f(uv.x + .2 * t, uv.y * 4);
        c += read_normal(at).r * m.tint.rgb;
        a = (read_mra((uv + h) * xm.z + s * vec2f(-.2, -1)).r + 1 + uv.y * (xm.x - 1)) * i.color.a
            * read_color2(vec2f(uv.x, uv.y + h - .5 * s)).r * xm.y;
    } else if kind == 5 {
        if dot(n, v) < 0 { discard; }
        var s = fract(t / 60);
        let h = e.c.w;
        c += (dot(c, GRAY) - c) * raise(uv.y, 1.5);
        let o = read_color(vec2f(uv.x * 3.5 - 18 * s, 12 * s)).rgb;
        s *= xm.w;
        let at = vec2f(.12857, (o.x + o.y + o.z) * .02 + .12857) * 2 + (uv * vec2f(.2, .85) + h) * xm.z + s * vec2f(-.9, -60);
        c += read_normal(at).r * c;
        a = (read_mra((uv + h) * xm.z + vec2f(0, -60 * s)).r + 1.2 - uv.y * (i.color.r * 5 + 1.2)) * i.color.a
            * read_color2(vec2f(uv.y * .5 + h - 21 * s, uv.x)).r * xm.y;
    } else if kind == 7 {
        // the line around a bomb site. It adds over the background, as the two below. Only the one of Breeze (xn.y) turns its picture and
        // softens its edges, and only those with xn.x fade where something is right behind
        var at = uv * xm.zw;
        if xn.y != 0 { at = vec2f(1 - uv.y, uv.x) * xm.zw + .5 - .5 * xm.zw; }
        var k = read_color(at + t * xm.xy).rgb * c;
        if xn.y != 0 { k *= saturate(k.r); }
        if xn.x != 0 { k *= min(1, behind * xn.x); }
        return vec4f(k, 0);
    } else if kind == 10 {
        var at = uv - .5;
        at = vec2f(at.x * xm.z - at.y * xm.w, at.x * xm.w + at.y * xm.z) + .5;
        var dots = fract(abs(at) * xn.x);
        dots = 4 * dots * (1 - dots);
        let k = (textureSample(t_color, s_game, floor(at * xn.x) / xn.x + t * xm.xy).r + xn.y) * xn.z + min(dots.x, dots.y);
        return vec4f(c * saturate(round(k)), 0);
    } else if kind == 11 {
        return vec4f(c * saturate(textureSample(t_color, s_game, uv).r * xm.x), 0);
    } else if kind == 8 {
        if dot(n, v) < 0 { discard; }
        a = read_color(uv + vec2f(t * xm.z, 0)).r * i.color.a * xm.x * .96 * (1 - raise(1 - saturate(dot(n, v)), xm.y))
            * min(1, behind * .2);
    } else if kind == 9 {
        // still water: lit or in the shade, by a picture that covers the model
        let p = i.w - vec3f(e.a.w, e.b.w, e.c.w);
        let x = vec3f(e.a.x, e.b.x, e.c.x);
        let y = vec3f(e.a.y, e.b.y, e.c.y);
        let z = vec3f(e.a.z, e.b.z, e.c.z);
        let at = vec2f(dot(p, cross(y, z)), dot(p, cross(z, x))) / dot(x, cross(y, z));
        let k = mix(xn, vec4f(m.tint.rgb, xa.x), textureSample(t_color, s_game, (at - xm.xy) / xm.zw).r);
        c = k.rgb;
        a = k.a;
    } else {
        c = i.color.rgb;
        if has(16) { c *= saturate(read_color(uv + t * vec2f(-.015, -.01)).rgb + .85); }
    }
    a = saturate(a);
    if q.light.w == 10 {
        // study: where there is an effect
        a = saturate(a * 4);
        return vec4f(a, 0, a, a);
    }
    return vec4f(fog(c, i.w) * a, a);
}
