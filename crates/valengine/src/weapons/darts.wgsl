// A model stuck in the wall, lit only by the general light and by which side faces the sun.
struct Dart { vp: mat4x4f, m: mat4x4f, light: vec4f }

@group(0) @binding(0) var<uniform> q: Dart;
@group(1) @binding(0) var t_color: texture_2d<f32>;
@group(1) @binding(1) var s: sampler;

struct V { @builtin(position) p: vec4f, @location(0) n: vec3f, @location(1) uv: vec2f }

@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> V {
    return V(vec4f((q.m * vec4f(p, 1.)).xyz, 1.) * q.vp, (q.m * vec4f(n, 0.)).xyz, uv);
}

@fragment fn ps(v: V) -> @location(0) vec4f {
    let color = textureSample(t_color, s, v.uv).rgb;
    return vec4f(color * q.light.w * (1. + .5 * dot(normalize(v.n), q.light.xyz)), 1.);
}
