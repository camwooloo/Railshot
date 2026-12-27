struct Post { exposure: f32, time: f32, bloom: f32, vignette: f32 };
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var<uniform> post: Post;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4(p * 2.0 - 1.0, 0.0, 1.0), vec2(p.x, 1.0 - p.y));
}

fn s(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(src, samp, uv, 0.0).rgb; }
fn weigh(c: vec3<f32>) -> vec4<f32> {
    let w = 1.0 / (1.0 + max(c.r, max(c.g, c.b)));
    return vec4(c * w, w);
}

// First step down: keeps only what is bright, and tames single hot pixels.
@fragment fn fs_bright(v: V) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var sum = weigh(s(v.uv + t * vec2(-1.0, -1.0))) + weigh(s(v.uv + t * vec2(1.0, -1.0)))
        + weigh(s(v.uv + t * vec2(-1.0, 1.0))) + weigh(s(v.uv + t * vec2(1.0, 1.0)));
    let c = sum.rgb / sum.w;
    let l = max(c.r, max(c.g, c.b));
    return vec4(c * smoothstep(0.35, 1.6, l), 1.0);
}
@fragment fn fs_down(v: V) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    return vec4(s(v.uv) * 0.5 + (s(v.uv + t * vec2(-1.0, -1.0)) + s(v.uv + t * vec2(1.0, -1.0))
        + s(v.uv + t * vec2(-1.0, 1.0)) + s(v.uv + t * vec2(1.0, 1.0))) * 0.125, 1.0);
}
@fragment fn fs_up(v: V) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var c = (s(v.uv + t * vec2(-0.5, -0.5)) + s(v.uv + t * vec2(0.5, -0.5)) + s(v.uv + t * vec2(-0.5, 0.5)) + s(v.uv + t * vec2(0.5, 0.5))) / 6.0;
    c += (s(v.uv + t * vec2(-1.0, 0.0)) + s(v.uv + t * vec2(1.0, 0.0)) + s(v.uv + t * vec2(0.0, -1.0)) + s(v.uv + t * vec2(0.0, 1.0))) / 12.0;
    return vec4(c, 1.0);
}

fn film(x: vec3<f32>) -> vec3<f32> {
    // Narkowicz's fit of the ACES film curve.
    return saturate((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
}

@fragment fn fs_final(v: V) -> @location(0) vec4<f32> {
    var c = textureLoad(src, vec2<i32>(v.pos.xy), 0).rgb;
    c += textureSampleLevel(bloom_tex, samp, v.uv, 0.0).rgb * post.bloom;
    c *= post.exposure;
    let q = v.uv - 0.5;
    c *= 1.0 - post.vignette * smoothstep(0.12, 0.62, dot(q, q));
    // Bright colours lean towards white a little instead of clipping to flat orange.
    let peak = max(c.r, max(c.g, c.b));
    c = mix(c, vec3(peak), 0.10 * smoothstep(1.5, 8.0, peak));
    var o = film(c);
    o = select(1.055 * pow(o, vec3(1.0 / 2.4)) - 0.055, o * 12.92, o <= vec3(0.0031308));
    // Half a step of noise hides banding in the dark.
    let n = fract(52.9829189 * fract(dot(v.pos.xy + 5.588 * floor(post.time * 24.0) % 97.0, vec2(0.06711056, 0.00583715))));
    return vec4(o + (n - 0.5) / 200.0, 1.0);
}
