// Smaller levels of the reflection cube are blurred, for rougher surfaces.
struct Job { face: u32, rough: f32, size: f32, pad: f32 };
@group(0) @binding(0) var<uniform> job: Job;
@group(0) @binding(1) var raw: texture_cube<f32>;
@group(0) @binding(2) var samp: sampler;
const PI = 3.14159265;

struct V { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return V(vec4(p, 0.0, 1.0), p);
}
fn side(face: u32, p: vec2<f32>) -> vec3<f32> {
    switch face {
        case 0u: { return vec3(1.0, p.y, -p.x); }
        case 1u: { return vec3(-1.0, p.y, p.x); }
        case 2u: { return vec3(p.x, 1.0, -p.y); }
        case 3u: { return vec3(p.x, -1.0, p.y); }
        case 4u: { return vec3(p.x, p.y, 1.0); }
        default: { return vec3(-p.x, p.y, -1.0); }
    }
}
@fragment fn fs_shrink(v: V) -> @location(0) vec4<f32> {
    return vec4(textureSampleLevel(raw, samp, side(job.face, v.p), job.size).rgb, 1.0);
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let n = normalize(side(job.face, v.p));
    if (job.rough < 0.02) { return vec4(textureSampleLevel(raw, samp, n, 0.0).rgb, 1.0); }
    let a = job.rough * job.rough;
    let up = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.9);
    let t = normalize(cross(up, n));
    let b = cross(n, t);
    var sum = vec3(0.0); var weight = 0.0;
    let count = 64u;
    for (var i = 0u; i < count; i++) {
        let u = (f32(i) + 0.5) / f32(count);
        let phi = f32(i) * 2.39996;
        let c = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
        let s = sqrt(1.0 - c * c);
        let h = t * cos(phi) * s + b * sin(phi) * s + n * c;
        let l = 2.0 * c * h - n;
        let nl = dot(n, l);
        if (nl <= 0.0) { continue; }
        // Read a blurred level where samples are far apart, so that no bright spots appear.
        let d = c * c * (a * a - 1.0) + 1.0;
        let pdf = a * a / (PI * d * d) * 0.25 + 0.0001;
        let level = 0.5 * log2(6.0 * job.size * job.size / (4.0 * PI * f32(count) * pdf)) + 0.5;
        sum += min(textureSampleLevel(raw, samp, l, max(level, 0.0)).rgb, vec3(40.0)) * nl;
        weight += nl;
    }
    return vec4(sum / max(weight, 0.001), 1.0);
}
