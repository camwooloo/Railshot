// q: where the first letter ends (world y), exposure, how much it went up
struct Sign { vp: mat4x4f, q: vec4f }

@group(0) @binding(0) var<uniform> q: Sign;
@group(1) @binding(0) var t_shape: texture_2d<f32>;
@group(1) @binding(1) var s: sampler;

struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f, @location(1) light: f32, @location(2) y: f32 }

@vertex fn vs(@location(0) p: vec3f, @location(1) t: vec3f) -> V {
    return V(vec4f(p + vec3f(0, 0, q.q.z), 1) * q.vp, t.xy, t.z, p.y);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let shape = textureSample(t_shape, s, max(i.uv, vec2f(0))).r;
    let a = select(shape, 1., i.uv.x < 0);
    if a < .02 { discard; }
    // the lilac of the HUD and white, bright enough for the open sky
    let c = select(vec3f(1.7, 1.7, 1.75), vec3f(.62, .40, 1.9), i.y < q.q.x);
    return vec4f(c * i.light / q.q.y, a);
}
