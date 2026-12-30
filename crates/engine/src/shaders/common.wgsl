struct Light {
    pos_range: vec4<f32>,
    color_kind: vec4<f32>,   // w: 0 point, 1 spot
    dir_cos: vec4<f32>,      // w: cosine of the cone's edge
    extra: vec4<f32>,        // x: cosine of the inner cone, y: first shadow layer + 1 (0 without shadows), z: rays may reach this near to it (0 without shadows)
};
struct Frame {
    inv_view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    right: vec4<f32>,        // w: tan of half the view's width
    up: vec4<f32>,           // w: tan of half the view's height
    ambient: vec4<f32>,      // rgb, w: how clearly the large shapes in materials are drawn when texture detail is low
    mist: vec4<f32>,         // w: density
    misc: vec4<f32>,         // x: dust, y: light count, z: glow source count, w: shadow map size
    room_min: vec4<f32>,     // w: stains, dirt and moss
    room_max: vec4<f32>,     // w: 1 when it is a closed room
    sun_dir: vec4<f32>,      // towards the sun, w: 1 when there is one
    sun_color: vec4<f32>,    // w: tangent of its radius, for soft shadows
    sky_top: vec4<f32>,      // w: 1 when there is a sky
    sky_horizon: vec4<f32>,  // w: clouds
    sky_ground: vec4<f32>,   // w: stars
    shading: vec4<f32>,      // x: bands of light (0 is realistic), y: texture detail, z: facets, w: light on the rims
    effects: vec4<f32>,      // x: occlusion, y: bounced light, z: reflections, w: light shafts
    weather: vec4<f32>,      // x: wetness, y: rain, z: snow, w: haze
    screen: vec4<f32>,       // size in pixels, and one divided by it
    shift: vec4<f32>,        // xy: how far this frame is shifted, in units of clip space, z: how much sharper pictures on surfaces are, w: changes with every frame while several make up one picture
    grid_min: vec4<f32>,     // w: 1 when bounced light is ready
    grid_size: vec4<f32>,    // w: distance between two probes
    cube_at: vec4<f32>,      // where the reflections were captured, w: smallest level of the cube
    near_min: vec4<f32>,     // lowest corner of the cells that know which lamps reach them
    near_size: vec4<f32>,    // of one cell
    drawn: vec4<f32>,        // rgb: daylight on drawn models, w: how much the sun, shadows and lamps shape them
    shadow_proj: array<mat4x4<f32>, 16>,
    shadow_info: array<vec4<f32>, 16>, // x: near, y: far (0 for the sun), z: width in metres at 1 m, or of the whole map, w: unused
    lights: array<Light, 32>,
    glows: array<vec4<f32>, 8>, // position, and size + 100 * element, of things that throw embers
    materials: array<vec4<f32>, 16>, // tile size in metres, metalness, edge wear, normal strength
    detail: array<vec4<f32>, 16>,    // x: 1 / average brightness
    elements: array<vec4<f32>, 48>,  // deep, mid and hot colour of each element
};
struct Instance {
    pos: vec4<f32>,          // w: texture offset
    rot: vec4<f32>,
    scale_glow: vec4<f32>,
    tag: vec4<u32>,          // material, edge kind (0 none, 1 box, 2 cylinder), element, colour
};
/// The camera of this pass: the player's, a lamp's or a probe's.
struct Eye { view_proj: mat4x4<f32>, cam: vec4<f32> }; // w: time in seconds
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<uniform> eye: Eye;
@group(0) @binding(4) var<storage, read> near_lights: array<u32>;

/// The lamps that reach a place, one bit for each.
fn lamps_near(p: vec3<f32>) -> u32 {
    let c = floor((p - frame.near_min.xyz) / frame.near_size.xyz);
    if (any(c < vec3(0.0)) || any(c >= vec3(32.0, 8.0, 32.0))) { return 0u; }
    let u = vec3<u32>(c);
    return near_lights[u.x + 32u * (u.y + 8u * u.z)];
}

const PI = 3.14159265;

fn unpack(c: u32) -> vec3<f32> {
    let s = vec3<f32>((vec3(c) >> vec3(16u, 8u, 0u)) & vec3(255u)) / 255.0;
    return select(pow((s + 0.055) / 1.055, vec3(2.4)), s / 12.92, s <= vec3(0.04045));
}
fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
fn hash2(p: vec2<f32>) -> f32 {
    var v = vec2<u32>(vec2<i32>(floor(p)) + 65536) * vec2(1597334677u, 3812015801u);
    let n = (v.x ^ v.y) * 1597334677u;
    return f32((n ^ (n >> 15u)) & 0xffffffu) / 16777215.0;
}
fn noise2(p: vec2<f32>) -> f32 {
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(p), hash2(p + vec2(1.0, 0.0)), u.x), mix(hash2(p + vec2(0.0, 1.0)), hash2(p + vec2(1.0, 1.0)), u.x), u.y);
}
fn cloud_noise(p0: vec2<f32>) -> f32 {
    var p = p0; var sum = 0.0; var amp = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += amp * noise2(p);
        p = mat2x2(1.6, 1.2, -1.2, 1.6) * p + 3.1;
        amp *= 0.5;
    }
    return sum;
}

fn cloud_heap(p: vec2<f32>) -> f32 {
    let group = noise2(p * 0.55 + 7.0);
    let n = cloud_noise(p * 1.5 + vec2(noise2(p * 2.0), noise2(p * 2.0 + 5.0)) * 0.35);
    return n * 0.72 + group * 0.34;
}

/// The sky without clouds and stars, which is also what far things fade into.
fn clear_sky(dir: vec3<f32>) -> vec3<f32> {
    let up = dir.y;
    var c = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, pow(saturate(up), 0.5));
    c = mix(c, frame.sky_ground.rgb, smoothstep(0.0, -0.12, up));
    let s = max(dot(dir, frame.sun_dir.xyz), 0.0) * frame.sun_dir.w;
    let warm = frame.sun_color.rgb * (0.018 * pow(s, 8.0) + 0.05 * pow(s, 90.0));
    return c + warm * smoothstep(-0.1, 0.05, up);
}

/// The colour of the sky. The sun's disc is left out of captures, because the sun is a light there already.
fn sky(dir: vec3<f32>, disc: bool) -> vec3<f32> {
    if (frame.sky_top.w < 0.5) { return frame.mist.rgb * min(frame.mist.w * 30.0, 1.0); }
    let up = dir.y;
    var c = clear_sky(dir);
    let s = max(dot(dir, frame.sun_dir.xyz), 0.0) * frame.sun_dir.w;
    if (up > 0.0 && frame.sky_ground.w > 0.0) {
        // Stars sit in small cells of the sky, most of them faint.
        let a = abs(dir);
        var p = vec3(dir.xy / a.z, 3.0 + sign(dir.z));
        if (a.x >= a.y && a.x >= a.z) { p = vec3(dir.yz / a.x, 13.0 + sign(dir.x)); }
        else if (a.y >= a.z) { p = vec3(dir.xz / a.y, 23.0); }
        let cell = floor(p.xy * 90.0);
        let r = hash2(cell + p.z * 57.0);
        let d = length(fract(p.xy * 90.0) - 0.5);
        c += vec3(0.9, 0.95, 1.1) * smoothstep(0.985, 1.0, r) * smoothstep(0.28, 0.0, d) * frame.sky_ground.w * smoothstep(0.0, 0.25, up);
    }
    var cover = 0.0;
    if (up > 0.01 && frame.sky_horizon.w > 0.0) {
        let at = dir.xz / (up + 0.16) * 1.25 + eye.cam.w * vec2(0.004, 0.002);
        // Heaps of cloud: large groups, each with a billowing edge.
        let n = cloud_heap(at);
        let low = 0.70 - 0.50 * frame.sky_horizon.w;
        let edge = select(0.16, 0.035, frame.shading.x > 0.5);
        cover = smoothstep(low, low + edge, n) * smoothstep(0.01, 0.14, up);
        if (cover > 0.0) {
            // Light that gets through from the side of the sun: bright rims, and grey where the cloud is thick.
            let toward = normalize(frame.sun_dir.xz + vec2(0.001, 0.0)) * (0.10 + 0.12 * (1.0 - frame.sun_dir.y));
            let ahead = max(cloud_heap(at + toward) - low, 0.0) + 0.6 * max(cloud_heap(at + toward * 2.4) - low, 0.0);
            var lit = exp(-ahead * 5.5);
            let thick = saturate((n - low) * 2.6);
            if (frame.shading.x > 0.5) { lit = mix(0.35, 1.0, smoothstep(0.42, 0.50, lit)); }
            let light = frame.sun_color.rgb * frame.sun_dir.w * (0.05 + 0.24 * lit + (0.35 * pow(s, 6.0) + 1.2 * pow(s, 40.0)) * (1.0 - thick));
            let shade = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, 0.45) * mix(0.95, 0.62, thick);
            // Far clouds fade into the horizon.
            c = mix(c, mix(frame.sky_horizon.rgb, shade + light, smoothstep(0.0, 0.30, up)), cover * 0.96);
        }
    }
    if (disc && frame.sun_dir.w > 0.5) {
        let size = 0.99996 - frame.sun_color.w * frame.sun_color.w * 0.5;
        c += frame.sun_color.rgb * 30.0 * smoothstep(size, size + 0.00004, s) * (1.0 - cover);
    }
    return c;
}
