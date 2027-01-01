// The color math is that of the game's interface: texture times color in linear light, converted to the screen curve and blended
// in it.
// psM is the AnimatedUMG_Mat material: the drawing vanishes or appears in parts, in the order the dissolve texture dictates.

struct Q {
    // m, t: rectangle on screen; mat: place in the material; ex: dissolved, material opacity; who: color of the portrait of an
    // agent, 1 when the texture is one
    m: vec4f,
    t: vec4f,
    uv: vec4f,
    color: vec4f,
    mat: vec4f,
    ex: vec4f,
    who: vec4f,
}
@group(0) @binding(0) var<uniform> q: Q;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var dis: texture_2d<f32>;
@group(1) @binding(2) var cover: texture_2d<f32>;
@group(1) @binding(3) var s0: sampler;

struct V {
    @builtin(position) p: vec4f,
    @location(0) u: vec2f,
    @location(1) r: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let k = vec2f(f32(i & 1u), f32(i >> 1u));
    var o: V;
    let p = q.m.xy * k.x + q.m.zw * k.y + q.t.xy;
    o.p = vec4f(p.x * q.t.z - 1.0, 1.0 - p.y * q.t.w, 0.0, 1.0);
    o.u = mix(q.uv.xy, q.uv.zw, k);
    o.r = k * q.mat.xy + q.mat.zw;
    return o;
}

fn screen(l: vec3f) -> vec3f {
    let c = saturate(l);
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

// The portrait of Phaseguard: the agent mirrored, inside a circle, in shades of one color.
fn picture(u: vec2f) -> vec4f {
    let agent = q.who.w != 0.0;
    let c = textureSample(tex, s0, select(u, vec2f(1.0 - u.x, u.y), agent));
    if !agent { return c; }
    if c.a < 0.25 || dot(u - 0.5, u - 0.5) > 0.25 { return vec4f(0.0); }
    let light = dot(c.rgb, vec3f(0.3, 0.59, 0.11)) * c.a;
    let k = pow(q.who.rgb, vec3f(0.8));
    let sel = select(2.0 * light * k, 1.0 - 2.0 * (1.0 - light) * (1.0 - k), light >= 0.5);
    return vec4f(saturate(k * sel + 7.0 * light * light * k), 1.0);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let c = picture(i.u) * q.color;
    return vec4f(screen(c.rgb), saturate(c.a));
}

@fragment fn psM(i: V) -> @location(0) vec4f {
    let over = textureSample(cover, s0, i.r);
    let order = textureSample(dis, s0, i.r).r;
    var c = picture(i.u) * q.color;
    c = vec4f(c.rgb * c.a, c.a) + over;
    let a = saturate(c.a * saturate(1.0 + order - 2.0 * q.ex.x) / 0.7);
    return vec4f(screen(c.rgb), a * q.ex.y);
}
