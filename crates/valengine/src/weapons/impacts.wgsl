// The mark is projected: a thin box around the point, painted only where the surface already drawn passes inside it. Places are measured
// from the eye.
struct Mark {
    vp: mat4x4f, inv: mat4x4f,  // line by line: the vector goes on the left
    p: vec4f,  // w: half side
    n: vec4f,  // w: half height
    a: vec4f,  // w: strength
    screen: vec4f,  // z: 0 multiplies the background, 1 covers, 2 darkens by the red, 3 adds light of the glow color, -1 is a dent
    tone: vec4f,  // w: 1 texture of a single channel, 2 mirrored
    glow: vec4f,  // w: 1 fades towards the edge
}

@group(0) @binding(0) var<uniform> q: Mark;
@group(1) @binding(0) var t_depth: texture_depth_2d;
@group(2) @binding(0) var t_mark: texture_2d<f32>;
@group(2) @binding(1) var s: sampler;

const CORNERS = array<u32, 36>(0, 3, 1, 0, 2, 3, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 7, 3, 2, 6, 7, 0, 6, 2, 0, 4, 6, 1, 3, 7, 1, 7, 5);

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    var corners = CORNERS;
    let k = corners[i];
    let c = vec3f(f32(k & 1), f32(k >> 1 & 1), f32(k >> 2)) * 2. - 1.;
    return vec4f(q.p.xyz + (q.a.xyz * c.x + cross(q.n.xyz, q.a.xyz) * c.y) * q.p.w + q.n.xyz * c.z * q.n.w, 1.) * q.vp;
}

fn place(at: vec2i) -> vec3f {
    let u = (vec2f(at) + .5) / q.screen.xy * 2. - 1.;
    // outside of the image there is nothing, as in Direct3D
    let inside = all(at >= vec2i(0)) && all(at < vec2i(textureDimensions(t_depth)));
    var z = 0.;
    if inside { z = textureLoad(t_depth, at, 0); }
    let w = vec4f(u.x, -u.y, max(z, 1e-7), 1.) * q.inv;
    return w.xyz / w.w;
}

@fragment fn ps(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let k = vec2i(at.xy);
    let w = place(k);
    let d = w - q.p.xyz;
    if abs(dot(d, q.n.xyz)) > q.n.w { discard; }
    let b = cross(q.n.xyz, q.a.xyz);
    var uv = vec2f(dot(d, q.a.xyz), dot(d, b)) / q.p.w * .5 + .5;
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { discard; }
    let x1 = place(k + vec2i(1, 0)) - w;
    let x0 = w - place(k - vec2i(1, 0));
    let y1 = place(k + vec2i(0, 1)) - w;
    let y0 = w - place(k - vec2i(0, 1));
    let dx = select(x0, x1, dot(x1, x1) < dot(x0, x0));
    let dy = select(y0, y1, dot(y1, y1) < dot(y0, y0));
    let f = cross(dx, dy);
    if abs(dot(f, q.n.xyz)) < .35 * length(f) { discard; }
    var gx = vec2f(dot(dx, q.a.xyz), dot(dx, b)) / q.p.w * .5;
    var gy = vec2f(dot(dy, q.a.xyz), dot(dy, b)) / q.p.w * .5;
    if q.tone.w > 1.5 {
        uv.x = 1. - uv.x;
        gx.x = -gx.x;
        gy.x = -gy.x;
    }
    var t = textureSampleGrad(t_mark, s, uv, gx, gy);
    if q.tone.w % 2. > .5 { t = vec4f(t.rrr, t.a); }
    let kind = q.screen.z;
    let strength = q.a.w;
    if kind < 0. {
        // dent (M_Permafrost_Impact_Decal): the circle starts at tone.x and takes tone.y; as it fades, the texture eats it by tone.z
        let circle = smoothstep(q.tone.x, q.tone.x + q.tone.y, 1. - length(uv - .5));
        var inside = 1. - smoothstep(strength, strength + .1, mix(1. - circle, t.r, q.tone.z));
        inside *= smoothstep(0., 1., circle / .6) * mix(.5, 1., smoothstep(0., .5, strength));
        return vec4f(vec3f(mix(.5, smoothstep(0., 1., t.r), inside)), 1.);
    }
    if kind > 2. {
        let edge = saturate(1.4 - 2.8 * length(uv - .5));
        return vec4f(t.rgb * mix(vec3f(1.), t.rgb * edge * edge, q.glow.w) * q.glow.rgb, strength);
    }
    if kind > 1. { return vec4f(0., 0., 0., t.r * q.tone.x * strength); }
    if kind > 0. { return vec4f(t.rgb * q.screen.w, t.a * strength); }
    let seen = clamp(mix(vec3f(-q.tone.x), vec3f(1. + q.tone.x), t.rgb), vec3f(q.tone.y), vec3f(q.tone.z));
    return vec4f(mix(vec3f(.5), seen, strength), 1.);
}
