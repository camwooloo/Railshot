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
    sky_top: vec4<f32>,      // w: 1 when there is a sky, and up to 1 more for tall clouds
    sky_horizon: vec4<f32>,  // w: clouds
    sky_ground: vec4<f32>,   // w: stars
    shading: vec4<f32>,      // x: bands of light (0 is realistic), y: texture detail, z: facets, w: light on the rims
    effects: vec4<f32>,      // x: occlusion, y: bounced light, z: reflections, w: light shafts
    weather: vec4<f32>,      // x: wetness, y: rain, z: snow, or petals below 0, w: haze
    screen: vec4<f32>,       // size in pixels, and one divided by it
    shift: vec4<f32>,        // xy: how far this frame is shifted, in units of clip space, z: how much sharper pictures on surfaces are, w: changes with every frame while several make up one picture
    grid_min: vec4<f32>,     // w: 1 when bounced light is ready
    grid_size: vec4<f32>,    // w: distance between two probes
    cube_at: vec4<f32>,      // where the reflections were captured, w: smallest level of the cube
    near_min: vec4<f32>,     // lowest corner of the cells that know which lamps reach them
    near_size: vec4<f32>,    // of one cell
    drawn: vec4<f32>,        // rgb: daylight on drawn models, w: how much the sun, shadows and lamps shape them
    figures: vec4<f32>,      // x: how evenly figures are lit, whatever the place, yzw: colour of the tips of the grass, or below 0 where none grows
    fire: vec4<f32>,         // xy: where a fire glows behind the horizon, z: how strongly, w: how much bare earth shows between the grass
    air: vec4<f32>,          // x: how far clouds are drawn out into strokes, y: how fine the grass is
    shadow_proj: array<mat4x4<f32>, 16>,
    shadow_info: array<vec4<f32>, 16>, // x: near, y: far (0 for the sun), z: width in metres at 1 m, or of the whole map, w: unused
    lights: array<Light, 32>,
    glows: array<vec4<f32>, 8>, // position, and size + 100 * element, of things that throw embers
    materials: array<vec4<f32>, 16>, // tile size in metres, metalness, edge wear, normal strength
    detail: array<vec4<f32>, 16>,    // x: 1 / average brightness
    elements: array<vec4<f32>, 48>,  // deep, mid and hot colour of each element
    finer: vec4<f32>,        // strength of contact shadows, of relief, of fine detail up close, and of light from things nearby on the picture
    finest: vec4<f32>,       // strength of cloud shadows, of shadows inside materials, how patchy mist is, and how strong the bumps of materials are
    worn: vec4<f32>,         // how much dust and scratches there are, worn edges, seams between panels, and the width of a panel in metres
    marks: vec4<f32>,        // how many stains and markings there are, how many of them are painted, how round edges look, and light inside soft materials
    dome: vec4<f32>,         // x: turn of the picture of the sky, y: its strength, or 0 without one
};
struct Instance {
    pos: vec4<f32>,          // w: texture offset
    rot: vec4<f32>,
    scale_glow: vec4<f32>,
    tag: vec4<u32>,          // material, edge kind (0 none, 1 box, 2 cylinder) in the lowest two bits with its finish above, element, colour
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
/// How thick the grass stands at a place, from 0 for bare earth to 1.
fn grass_cover(at: vec2<f32>) -> f32 {
    let n = noise2(at * 0.21 + 60.0) * 0.52 + noise2(at * 0.63 + 11.0) * 0.32 + noise2(at * 2.1 + 5.0) * 0.16;
    let bare = frame.fire.w * 0.72 + 0.10;
    return smoothstep(bare - 0.10, bare + 0.12, n);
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

/// Whether the sky has tall clouds. They are a lot of code, so shaders for other skies leave them out.
override TOWERS: bool = true;

/// Whether a great fire glows behind the horizon. Only shaders for such skies have the code for it.
override FIRE_SKY: bool = false;

/// Smoke that a great fire lights from below, in torn tongues that rise and drift. Returns its light, and in w how much it hides.
fn fire_glow(dir: vec3<f32>) -> vec4<f32> {
    let flat_dir = normalize(dir.xz + vec2(1e-5, 0.0));
    let ahead = dot(flat_dir, frame.fire.xy);
    if (ahead < 0.45 || dir.y < -0.03) { return vec4(0.0); }
    let side = frame.fire.x * flat_dir.y - frame.fire.y * flat_dir.x;
    let time = eye.cam.w;
    var p = vec2(side * 3.4, dir.y * 3.0 - time * 0.012);
    p += vec2(cloud_noise(p * 1.3 + 7.0), cloud_noise(p * 1.3 + 31.0)) * 0.9 - 0.45;
    let smoke = cloud_noise(p * 1.9);
    let torn = 1.0 - abs(cloud_noise(p * 3.1 + 19.0) * 2.0 - 1.0);
    // Broad at its foot, narrower further up, and never with an even edge.
    let wide = 0.74 - 0.50 * dir.y;
    let near = saturate(1.0 - abs(side) / max(wide, 0.05)) * smoothstep(0.62, 0.02, dir.y + (smoke - 0.5) * 0.35);
    let heat = near * smoothstep(0.22, 0.85, smoke * 0.65 + torn * 0.35 + near * 0.30);
    let color = mix(vec3(0.34, 0.012, 0.008), vec3(1.25, 0.095, 0.020), smoothstep(0.25, 0.90, heat)) + vec3(1.1, 0.50, 0.14) * pow(heat, 9.0);
    return vec4(color * heat * frame.fire.z, near * 0.45);
}

/// Tall heaps of cloud above the horizon, built from round puffs. Returns their colour and how much they cover.
fn cloud_towers(dir: vec3<f32>, much: f32) -> vec4<f32> {
    let height = atan2(dir.y, length(dir.xz));
    if (height < -0.02 || height > 0.75) { return vec4(0.0); }
    let turn = atan2(dir.x, dir.z) + eye.cam.w * 0.0004;
    // Small billows come from bending the picture before the puffs are drawn.
    let fine = vec2(turn * 9.0, height * 10.0);
    let bend = vec2(cloud_noise(fine * 1.7), cloud_noise(fine * 1.7 + 31.0)) - 0.48;
    let sun_turn = atan2(frame.sun_dir.x, frame.sun_dir.z);
    var c = vec4(0.0);
    for (var layer = 0; layer < 2; layer++) {
        let near = f32(layer);
        // Whole numbers around, so that the ring closes.
        let around = select(11.0, 7.0, layer == 1);
        let wide = 2.0 * PI / around;
        let p = vec2(turn, height) + bend * (0.085 + 0.03 * near);
        let home = floor(p.x / wide);
        var best = -1.0; var normal = vec3(0.0); var low = 0.0; var tall = 1.0;
        for (var k = -1; k <= 1; k++) {
            let cell = home + f32(k);
            let seed = vec2(cell - around * floor(cell / around), 40.0 + near * 17.0);
            let r = hash2(seed);
            // Not everywhere, so that the sky shows between them.
            if (hash2(seed + vec2(0.0, 5.0)) > 0.45 + 0.5 * much) { continue; }
            let top = (0.10 + 0.34 * r * r + 0.06 * near) * (0.55 + 0.45 * much);
            // Most of the sky is above this cloud, so look no further there.
            if (p.y > top + 0.19) { continue; }
            let middle = (cell + 0.3 + 0.4 * hash2(seed + vec2(0.0, 9.0))) * wide;
            if (abs(p.x - middle) > wide * 0.62 + 0.19) { continue; }
            for (var i = 0; i < 13; i++) {
                let t = f32(i) / 12.0;
                let h = hash2(seed + vec2(f32(i) * 7.0 + 60.0, 3.0)) * 2.0 - 1.0;
                let puff = vec2(middle + h * wide * 0.62 * pow(1.0 - t, 0.8), top * t * (1.0 - 0.25 * abs(h)));
                let size = mix(0.105, 0.060, t) * (0.75 + 0.5 * hash2(seed + vec2(f32(i) * 5.0 + 90.0, 8.0))) * (0.75 + 0.5 * top / 0.4);
                let d = p - puff;
                let z2 = size * size - dot(d, d);
                if (z2 <= 0.0) { continue; }
                let z = sqrt(z2) + size * 0.4 * h;
                if (z > best) { best = z; normal = vec3(d, sqrt(z2)) / size; low = p.y; tall = top + 0.05; }
            }
        }
        if (best <= -1.0) { continue; }
        // Light as on the parts of a painted cloud: white where the sun is, blue below.
        var side = turn - sun_turn;
        side = -sin(side);
        let l = normalize(vec3(side * 0.75, 0.62 + frame.sun_dir.y * 0.4, 0.42));
        let n = normalize(normal + vec3(bend * 1.7, 0.0));
        let lit = dot(n, l) + 0.18 * (low / tall - 0.5);
        let tone = 0.55 * smoothstep(0.12, 0.26, lit) + 0.45 * smoothstep(0.52, 0.72, lit);
        let shade = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, 0.34) * 0.98;
        // Whiter than the sunlight, because the eye takes clouds for white.
        let white = mix(vec3(dot(frame.sun_color.rgb, vec3(0.3, 0.5, 0.2))), frame.sun_color.rgb, 0.35);
        let light = white * frame.sun_dir.w * 0.27 + frame.sky_horizon.rgb * 0.30;
        var o = mix(shade, light, tone);
        // The feet of the clouds sink into the haze.
        o = mix(clear_sky(dir), o, smoothstep(-0.01, 0.13 + 0.05 * (1.0 - near), height) * mix(0.72, 0.96, near));
        let edge = smoothstep(0.0, 0.05, normal.z);
        c = vec4(mix(c.rgb, o, edge), max(c.a, edge));
    }
    return c;
}

/// Whether the sky is a picture of a real one.
override DOME: bool = false;
@group(1) @binding(11) var dome_tex: texture_2d<f32>;
fn dome_at(dir: vec3<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(dome_tex));
    let turn = atan2(dir.x, -dir.z) + frame.dome.x;
    let at = vec2(fract(turn / 6.2831853 + 0.5), acos(clamp(dir.y, -1.0, 1.0)) / 3.1415927) * vec2<f32>(size) - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    // It goes on at its other side, which a sampler would not know.
    let x = vec2((base.x + size.x) % size.x, (base.x + 1) % size.x);
    let y = clamp(vec2(base.y, base.y + 1), vec2(0), vec2(size.y - 1));
    let above = mix(textureLoad(dome_tex, vec2(x.x, y.x), 0).rgb, textureLoad(dome_tex, vec2(x.y, y.x), 0).rgb, f.x);
    let below = mix(textureLoad(dome_tex, vec2(x.x, y.y), 0).rgb, textureLoad(dome_tex, vec2(x.y, y.y), 0).rgb, f.x);
    return mix(above, below, f.y) * frame.dome.y;
}

/// The colour of the sky. The sun's disc is left out of captures, because the sun is a light there already.
fn sky(dir: vec3<f32>, disc: bool) -> vec3<f32> {
    if (frame.sky_top.w < 0.5) { return frame.mist.rgb * min(frame.mist.w * 30.0, 1.0); }
    // A sun as bright as the real one would only leave spots of stray light around things.
    if (DOME && frame.dome.y > 0.0) { return min(dome_at(dir), vec3(select(40.0, 1000.0, disc))); }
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
        let strokes = frame.air.x;
        var at = dir.xz / (up + 0.16) * 1.25 + eye.cam.w * vec2(0.004, 0.002);
        // Strokes run slantwise across the sky, a little bent, and are much longer than wide.
        let along = vec2(at.x * 0.86 + at.y * 0.51, at.y * 0.86 - at.x * 0.51);
        at = mix(at, vec2(along.x * 0.34, along.y * 1.15 + 0.35 * sin(along.x * 0.9 + 1.0)), strokes);
        // Heaps of cloud: large groups, each with a billowing edge.
        let n = cloud_heap(at);
        let low = 0.70 - 0.50 * frame.sky_horizon.w;
        let edge = mix(select(0.16, 0.035, frame.shading.x > 0.5), 0.36, strokes);
        cover = smoothstep(low, low + edge, n) * smoothstep(0.01, 0.14, up) * (1.0 - 0.36 * strokes);
        if (cover > 0.0) {
            // Light that gets through from the side of the sun: bright rims, and grey where the cloud is thick.
            let toward = normalize(frame.sun_dir.xz + vec2(0.001, 0.0)) * (0.10 + 0.12 * (1.0 - frame.sun_dir.y));
            let ahead = max(cloud_heap(at + toward) - low, 0.0) + 0.6 * max(cloud_heap(at + toward * 2.4) - low, 0.0);
            var lit = exp(-ahead * 5.5);
            let thick = saturate((n - low) * 2.6);
            if (frame.shading.x > 0.5) { lit = mix(0.35, 1.0, smoothstep(0.42, 0.50, lit)); }
            let light = frame.sun_color.rgb * frame.sun_dir.w * (0.05 + 0.24 * lit + (0.35 * pow(s, 6.0) + 1.2 * pow(s, 40.0)) * (1.0 - thick)) * (1.0 - 0.45 * strokes);
            let shade = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, 0.45) * mix(0.95, 0.62, thick);
            // Far clouds fade into the horizon.
            c = mix(c, mix(frame.sky_horizon.rgb, shade + light, smoothstep(0.0, 0.30, up)), cover * 0.96);
        }
    }
    if (TOWERS && frame.sky_top.w > 1.0) {
        let tower = cloud_towers(dir, frame.sky_top.w - 1.0);
        c = mix(c, tower.rgb, tower.a);
        cover = max(cover, tower.a);
    }
    if (FIRE_SKY) {
        let f = fire_glow(dir);
        c = c * (1.0 - f.w) + f.rgb;
    }
    if (disc && frame.sun_dir.w > 0.5) {
        let size = 0.99996 - frame.sun_color.w * frame.sun_color.w * 0.5;
        c += frame.sun_color.rgb * 30.0 * smoothstep(size, size + 0.00004, s) * (1.0 - cover);
    }
    return c;
}
