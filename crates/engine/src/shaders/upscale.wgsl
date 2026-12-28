// Builds a large, smooth picture out of small ones. Every frame looks at slightly different points of the scene,
// and what earlier frames saw is moved along with the things in it.
struct Upscale {
    reproject: mat4x4<f32>,  // from a place on the picture now to its place on the last one, for far away things
    small: vec4<f32>,        // size of the scene as drawn, and one divided by it
    large: vec4<f32>,        // size of the finished picture, and one divided by it
    jitter: vec2<f32>,       // how far this frame is shifted, in small pixels
    exposure: f32,
    fresh: f32,              // 1 when there is no earlier picture to use
};
@group(0) @binding(0) var now: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
@group(0) @binding(3) var past: texture_2d<f32>;    // w: how much has been seen of this pixel so far
@group(0) @binding(4) var soft: sampler;
@group(0) @binding(5) var<uniform> u: Upscale;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4(p * 2.0 - 1.0, 0.0, 1.0), vec2(p.x, 1.0 - p.y));
}

/// How the sky moved, for DLSS. Things write their own motion when they are drawn.
@fragment fn fs_far(v: V) -> @location(0) vec4<f32> {
    let old = u.reproject * vec4(v.uv.x * 2.0 - 1.0, 1.0 - v.uv.y * 2.0, 0.0, 1.0);
    return vec4(vec2(old.x, -old.y) / old.w * 0.5 + 0.5 - v.uv, 0.0, 0.0);
}

// Very bright pixels count for less, or they would flicker.
fn tame(c: vec3<f32>) -> vec3<f32> { let e = c * u.exposure; return e / (1.0 + max(e.r, max(e.g, e.b))); }
fn wild(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - max(c.r, max(c.g, c.b)), 0.002) / u.exposure; }
fn ycc(c: vec3<f32>) -> vec3<f32> { return vec3(dot(c, vec3(0.25, 0.5, 0.25)), 0.5 * (c.r - c.b), dot(c, vec3(-0.25, 0.5, -0.25))); }
fn rgb(c: vec3<f32>) -> vec3<f32> { let t = c.x - c.z; return vec3(t + c.y, c.x + c.z, t - c.y); }

/// A sharp look at the earlier picture between its pixels, with five samples (Catmull-Rom without the corners).
fn earlier(uv: vec2<f32>) -> vec4<f32> {
    let at = uv * u.large.xy;
    let mid = floor(at - 0.5) + 0.5;
    let f = at - mid;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (mid - 1.0) * u.large.zw;
    let p12 = (mid + w2 / w12) * u.large.zw;
    let p3 = (mid + 2.0) * u.large.zw;
    var sum = vec4(0.0); var weight = 0.0;
    var at5 = array<vec3<f32>, 5>(vec3(p12.x, p0.y, w12.x * w0.y), vec3(p0.x, p12.y, w0.x * w12.y), vec3(p12, w12.x * w12.y),
        vec3(p3.x, p12.y, w3.x * w12.y), vec3(p12.x, p3.y, w12.x * w3.y));
    for (var i = 0; i < 5; i++) {
        let c = textureSampleLevel(past, soft, at5[i].xy, 0.0);
        sum += vec4(tame(c.rgb), c.w) * at5[i].z;
        weight += at5[i].z;
    }
    return max(sum / weight, vec4(0.0));
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let most = vec2<i32>(u.small.xy) - 1;
    let at = v.uv * u.small.xy;
    // The small pixel whose point of view lies nearest.
    let mid = clamp(vec2<i32>(floor(at + u.jitter)), vec2(0), most);
    let ratio = u.large.x * u.small.z;

    var sum = vec3(0.0); var weight = 0.0; var near = 0.0;
    var mean = vec3(0.0); var square = vec3(0.0);
    var closest = 0.0; var closest_at = mid;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let p = clamp(mid + vec2(x, y), vec2(0), most);
        let c = ycc(tame(textureLoad(now, p, 0).rgb));
        let d = vec2<f32>(mid + vec2(x, y)) + 0.5 - u.jitter - at;
        let w = exp(-2.3 * dot(d, d));
        sum += c * w; weight += w;
        near = max(near, exp(-2.3 * dot(d, d) * ratio * ratio));
        mean += c; square += c * c;
        // Edges shift with the thing in front.
        let z = textureLoad(depth, p, 0);
        if (z > closest) { closest = z; closest_at = p; }
    }}
    let c = sum / weight;
    mean /= 9.0;
    let spread = sqrt(max(square / 9.0 - mean * mean, vec3(0.0)));

    var shift = vec2(0.0);
    if (closest > 0.0) { shift = textureLoad(motion, closest_at, 0).xy; }
    else {
        let old = u.reproject * vec4(v.uv.x * 2.0 - 1.0, 1.0 - v.uv.y * 2.0, 0.0, 1.0);
        shift = vec2(old.x, -old.y) / old.w * 0.5 + 0.5 - v.uv;
    }
    let from_uv = v.uv + shift;
    if (u.fresh > 0.5 || any(from_uv < vec2(0.0)) || any(from_uv > vec2(1.0))) { return vec4(wild(max(rgb(c), vec3(0.0))), near); }

    let old = earlier(from_uv);
    let speed = length(shift * u.large.xy);
    // Anything that can't be there any more is pulled to what is around it now.
    let room = spread * mix(1.6, 1.0, saturate(speed * 0.25)) + 0.002;
    let was = ycc(old.rgb);
    let off = (was - mean) / room;
    let far = max(abs(off.x), max(abs(off.y), abs(off.z)));
    let kept = select(was, mean + (was - mean) / far, far > 1.0);
    // The more had to change, the less the earlier picture is worth.
    let trust = old.w * mix(1.0, 0.35, saturate((far - 1.0) * 0.5));
    let new_weight = max(near, 0.02);
    let mixed = (kept * trust + c * new_weight) / (trust + new_weight);
    let limit = mix(8.0, 4.0, saturate(speed * 0.1));
    return vec4(wild(max(rgb(mixed), vec3(0.0))), min(trust + new_weight, limit));
}
