struct Post {
    exposure: f32, time: f32, bloom: f32, vignette: f32,
    contrast: f32, saturation: f32, warmth: f32, grain: f32,
    tone: f32, pixel: f32, levels: f32, outline: f32,       // tone: 0 none, 1 film, 2 natural, 3 neutral
    outline_color: vec4<f32>,
    dark_tint: vec4<f32>,                                   // rgb, w: brightness of the first step for bloom
    light_tint: vec4<f32>,
    focus: f32, blur: f32, paint: f32, fringe: f32,
    size: vec4<f32>,                                        // of the picture, z: how much to sharpen, w: 1 when lines are still to be drawn
    adapt: vec4<f32>,                                       // x: how much bright scenes are turned down, y: halo around pale things
    edge_left: vec4<f32>,                                   // rgb as seen, w: width of the line of colour beside things
    edge_right: vec4<f32>,
    lens: vec4<f32>,                                        // flare, streaks, dirt, distortion
    grade: vec4<f32>,                                       // local exposure, vibrance, one divided by gamma, where black begins
    more: vec4<f32>,                                        // green tint, bars, how much of a frame's motion is smeared
};
/// The rarer things a lens and a colour grader do. Only pictures that ask for one of them pay for the code.
override MORE: bool = false;
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var<uniform> post: Post;
@group(0) @binding(4) var depth_tex: texture_depth_2d;
@group(0) @binding(5) var pre_tex: texture_2d<f32>;
@group(0) @binding(6) var stray_tex: texture_2d<f32>;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) level: f32 };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { return corner(i); }
fn corner(i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4(p * 2.0 - 1.0, 0.0, 1.0), vec2(p.x, 1.0 - p.y), 1.0);
}
/// The eye gets used to bright scenes. The glow is a blurred copy of all that is bright, so a few looks at it are enough.
@vertex fn vs_final(@builtin(vertex_index) i: u32) -> V {
    var o = corner(i);
    if (post.adapt.x > 0.0) {
        var sum = 0.0;
        for (var y = 0; y < 6; y++) { for (var x = 0; x < 10; x++) {
            let c = textureSampleLevel(bloom_tex, samp, (vec2(f32(x), f32(y)) + 0.5) / vec2(10.0, 6.0), 0.0).rgb * post.exposure;
            let l = dot(c, vec3(0.2126, 0.7152, 0.0722)) / 5.0;
            sum += l / (1.0 + l * 0.25);
        }}
        o.level = 1.0 / (1.0 + post.adapt.x * 2.2 * max(sum / 60.0 - 0.08, 0.0));
    }
    return o;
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
    // A halo comes from everything pale, not only from what shines.
    return vec4(c * mix(smoothstep(0.35, 1.6, l * post.dark_tint.w), smoothstep(0.18, 0.95, l * post.dark_tint.w), min(post.adapt.y, 1.0)), 1.0);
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

fn distance_in(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_tex));
    return 0.05 / max(textureLoad(depth_tex, clamp(p, vec2(0), size - 1), 0), 1e-6);
}
/// The scene may have been drawn smaller than the finished picture.
fn distance_at(p: vec2<f32>) -> f32 { return distance_in(vec2<i32>(p / post.size.xy * vec2<f32>(textureDimensions(depth_tex)))); }

// Things away from the point of focus blur, as in a camera.
fn blur_of(z: f32, focus: f32) -> f32 { return clamp((1.0 - focus / z) * post.blur * 14.0, -14.0, 14.0) * post.size.y / 1080.0; }
@fragment fn fs_focus(v: V) -> @location(0) vec4<f32> {
    var focus = post.focus;
    if (focus <= 0.0) {
        // Whatever is in the middle of the picture.
        focus = 1000.0;
        for (var i = 0; i < 9; i++) {
            let at = (vec2(0.5) + (vec2(f32(i % 3), f32(i / 3)) - 1.0) * 0.02) * post.size.xy;
            focus = min(focus, distance_at(at));
        }
    }
    let here = distance_at(v.pos.xy);
    let own = abs(blur_of(here, focus));
    var sum = s(v.uv); var weight = 1.0;
    let most = 14.0 * abs(post.blur) * post.size.y / 1080.0;
    let turn = fract(52.9829189 * fract(dot(v.pos.xy, vec2(0.06711056, 0.00583715)))) * 6.283;
    for (var i = 0; i < 40; i++) {
        let r = sqrt((f32(i) + 0.5) / 40.0) * most;
        let a = f32(i) * 2.39996 + turn;
        let o = vec2(cos(a), sin(a)) * r;
        let z = distance_at(v.pos.xy + o);
        var size = abs(blur_of(z, focus));
        // What lies behind must not spread over what is sharp in front of it.
        if (z > here) { size = min(size, own * 2.0); }
        let w = smoothstep(r - 1.0, r + 1.0, size);
        sum += s(v.uv + o / post.size.xy) * w; weight += w;
    }
    return vec4(sum / weight, 1.0);
}

/// Fast approximate smoothing of edges: where brightness jumps, the picture is blurred along the edge.
@fragment fn fs_edges(v: V) -> @location(0) vec4<f32> {
    let t = 1.0 / post.size.xy;
    let mid = s(v.uv);
    let l = vec4(tone_of(s(v.uv + t * vec2(-0.5, -0.5))), tone_of(s(v.uv + t * vec2(0.5, -0.5))), tone_of(s(v.uv + t * vec2(-0.5, 0.5))), tone_of(s(v.uv + t * vec2(0.5, 0.5))));
    let m = tone_of(mid);
    let low = min(m, min(min(l.x, l.y), min(l.z, l.w)));
    let high = max(m, max(max(l.x, l.y), max(l.z, l.w)));
    if (high - low < max(0.04, high * 0.10)) { return vec4(mid, 1.0); }
    var dir = vec2(-((l.x + l.y) - (l.z + l.w)), (l.x + l.z) - (l.y + l.w));
    let less = max((l.x + l.y + l.z + l.w) * 0.03, 0.008);
    dir = clamp(dir / (min(abs(dir.x), abs(dir.y)) + less), vec2(-8.0), vec2(8.0)) * t;
    let a = (even(s(v.uv - dir / 6.0)) + even(s(v.uv + dir / 6.0))) * 0.5;
    let b = a * 0.5 + (even(s(v.uv - dir * 0.5)) + even(s(v.uv + dir * 0.5))) * 0.25;
    let lb = dot(b, vec3(0.299, 0.587, 0.114));
    return vec4(uneven(select(b, a, lb < low || lb > high)), 1.0);
}
// Very bright pixels must not win over all around them.
fn even(c: vec3<f32>) -> vec3<f32> { let e = c * post.exposure; return e / (1.0 + max(e.r, max(e.g, e.b))); }
fn uneven(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - max(c.r, max(c.g, c.b)), 0.002) / max(post.exposure, 0.001); }
fn tone_of(c: vec3<f32>) -> f32 { return sqrt(dot(even(c), vec3(0.299, 0.587, 0.114))); }

/// How far something has come since the last picture, as long as the shutter was open. `bloom_tex` holds the motion here.
fn smear(uv: vec2<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(bloom_tex));
    let m = textureLoad(bloom_tex, vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0)), 0).xy * post.more.z * post.size.xy;
    let long = length(m);
    return m * min(1.0, post.size.y * 0.05 / max(long, 0.001));
}
@fragment fn fs_motion(v: V) -> @location(0) vec4<f32> {
    let own = smear(v.uv);
    // Something fast nearby smears over what stands still beside it.
    var most = own;
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996;
        let m = smear(v.uv + vec2(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 12.0) * post.size.y * 0.03 / post.size.xy);
        if (dot(m, m) > dot(most, most)) { most = m; }
    }
    let long = length(most);
    let mid = s(v.uv);
    if (long < 0.7) { return vec4(mid, 1.0); }
    let here = distance_at(v.pos.xy);
    let own_long = length(own);
    let shift = hash(v.pos.xy) - 0.5;
    var sum = weigh(mid) * (1.0 / max(own_long, 1.0) + 0.05);
    for (var i = 0; i < 14; i++) {
        let k = (f32(i) + 0.5 + shift) / 14.0 - 0.5;
        let off = most * k;
        let uv = v.uv + off / post.size.xy;
        let z = distance_at(uv * post.size.xy);
        let there = length(smear(uv));
        let d = abs(k) * long;
        // What is in front smears over this place if it is fast enough, and what is behind shows if this place itself is.
        let front = saturate((here - z) / (0.02 * here) + 0.5);
        let w = front * saturate(1.0 - d / max(there, 0.5)) + (1.0 - front) * saturate(1.0 - d / max(own_long, 0.5))
            + saturate(there - d) * saturate(own_long - d);
        sum += weigh(s(uv)) * w / long;
    }
    return vec4(sum.rgb / sum.w, 1.0);
}

// Brush strokes: each pixel takes the average of the calmest of the four areas around it.
@fragment fn fs_paint(v: V) -> @location(0) vec4<f32> {
    let radius = i32(round(clamp(post.paint * 5.0 * post.size.y / 1080.0, 1.0, 8.0)));
    let at = vec2<i32>(v.pos.xy);
    let most = vec2<i32>(post.size.xy) - 1;
    var best = vec3(0.0); var least = 1e9;
    for (var q = 0; q < 4; q++) {
        let dir = vec2(select(-1, 1, (q & 1) == 1), select(-1, 1, q > 1));
        var mean = vec3(0.0); var square = vec3(0.0);
        for (var y = 0; y <= radius; y++) { for (var x = 0; x <= radius; x++) {
            let c = textureLoad(src, clamp(at + vec2(x, y) * dir, vec2(0), most), 0).rgb;
            let k = c / (1.0 + c);
            mean += k; square += k * k;
        }}
        let n = f32((radius + 1) * (radius + 1));
        mean /= n;
        let spread = dot(abs(square / n - mean * mean), vec3(1.0));
        if (spread < least) { least = spread; best = mean; }
    }
    return vec4(best / max(1.0 - best, vec3(0.001)), 1.0);
}

fn film(x: vec3<f32>) -> vec3<f32> {
    // Narkowicz's fit of the ACES film curve.
    return saturate((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
}
/// Troy Sobotka's AgX, in the short form by Benjamin Wrensch: bright colours turn pale, as for an eye or a camera.
fn natural(c0: vec3<f32>) -> vec3<f32> {
    let into = mat3x3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let back = mat3x3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    var x = clamp(log2(max(into * c0, vec3(1e-10))), vec3(-12.47393), vec3(4.026069));
    x = (x + 12.47393) / 16.5;
    let x2 = x * x; let x4 = x2 * x2;
    var y = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    // A little more punch than the plain curve.
    let grey = dot(y, vec3(0.2126, 0.7152, 0.0722));
    y = pow(max(y, vec3(0.0)), vec3(1.12));
    y = max(mix(vec3(grey), y, 1.18), vec3(0.0));
    return pow(saturate(back * y), vec3(2.2));
}
/// The Khronos neutral curve: colours stay as they were chosen until they are very bright.
fn neutral(c0: vec3<f32>) -> vec3<f32> {
    let start = 0.8 - 0.04;
    let x = min(c0.r, min(c0.g, c0.b));
    let off = select(0.04, x - 6.25 * x * x, x < 0.08);
    var c = c0 - off;
    let peak = max(c.r, max(c.g, c.b));
    if (peak < start) { return max(c, vec3(0.0)); }
    let d = 1.0 - start;
    let top = 1.0 - d * d / (peak + d - start);
    c *= top / peak;
    let g = 1.0 - 1.0 / (0.15 * (peak - top) + 1.0);
    return mix(c, vec3(top), g);
}

/// Where the picture is looked up, bent as by a lens.
fn bent(uv: vec2<f32>) -> vec2<f32> {
    let q = uv - 0.5;
    let k = post.lens.w * 0.45;
    return 0.5 + q * (1.0 + k * dot(q, q)) / max(1.0 + k * 0.5, 1.0);
}
/// Only what is really bright makes ghosts and streaks.
@fragment fn fs_blaze(v: V) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var sum = vec4(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { sum += weigh(s(v.uv + vec2(f32(x), f32(y)) * t * 1.5)); } }
    let c = sum.rgb / sum.w;
    let l = max(c.r, max(c.g, c.b)) * post.exposure;
    return vec4(min(c * smoothstep(1.2, 4.0, l), vec3(40.0)), 1.0);
}
fn blaze(uv: vec2<f32>) -> vec3<f32> {
    if (any(uv < vec2(0.0)) || any(uv > vec2(1.0))) { return vec3(0.0); }
    return s(uv);
}
/// A few looks around, so that ghosts are soft discs.
fn soft_blaze(uv: vec2<f32>, size: f32) -> vec3<f32> {
    var c = vec3(0.0);
    for (var i = 0; i < 9; i++) {
        let a = f32(i) * 2.39996;
        c += blaze(uv + vec2(cos(a), sin(a) * post.size.x / post.size.y) * sqrt((f32(i) + 0.3) / 9.0) * size);
    }
    return c / 9.0;
}
fn smooth_noise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let h = vec4(chance(i), chance(i + vec2(1.0, 0.0)), chance(i + vec2(0.0, 1.0)), chance(i + vec2(1.0, 1.0)));
    return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}
fn chance(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
/// Light that goes astray between the glasses of a lens.
@fragment fn fs_astray(v: V) -> @location(0) vec4<f32> {
    let uv = v.uv;
    let wide = post.size.x / post.size.y;
    var c = vec3(0.0);
    if (post.lens.x > 0.0) {
        let back = 1.0 - uv;
        let way = 0.5 - back;
        var tints = array<vec3<f32>, 5>(vec3(1.0, 0.75, 0.5), vec3(0.5, 0.8, 1.0), vec3(0.6, 1.0, 0.7), vec3(1.0, 0.6, 0.9), vec3(0.7, 0.8, 1.0));
        var places = array<f32, 5>(0.35, 0.72, 1.28, 1.62, -0.55);
        var sizes = array<f32, 5>(0.010, 0.024, 0.016, 0.034, 0.045);
        for (var i = 0; i < 5; i++) {
            let at = back + way * places[i];
            c += soft_blaze(at, sizes[i]) * tints[i] * smoothstep(0.62, 0.1, distance(at, vec2(0.5))) * 0.06;
        }
        // A ring as far from the middle as the light is from the other side.
        let round = normalize(way * vec2(wide, 1.0) + 1e-5) / vec2(wide, 1.0) * 0.42;
        let halo = vec3(soft_blaze(back + round * 0.95, 0.012).r, soft_blaze(back + round, 0.012).g, soft_blaze(back + round * 1.05, 0.012).b);
        c += halo * 0.05 * smoothstep(0.1, 0.4, length(way));
        c *= post.lens.x;
    }
    if (post.lens.y > 0.0) {
        var line = vec3(0.0); var sum = 0.0;
        for (var i = -40; i <= 40; i++) {
            let k = f32(i) / 40.0;
            let w = exp(-abs(k) * 3.5) * (0.15 + abs(k));
            line += blaze(uv + vec2(k * abs(k) * 0.45, 0.0)) * w; sum += w;
        }
        c += line / sum * vec3(0.25, 0.50, 1.25) * 0.7 * post.lens.y;
    }
    return vec4(c, 1.0);
}
/// Specks and smears on the front glass, lit by what is bright.
fn dirt(uv: vec2<f32>) -> vec3<f32> {
    let p = uv * vec2(post.size.x / post.size.y, 1.0);
    let smears = smoothstep(0.52, 0.85, smooth_noise(p * vec2(5.0, 9.0) + smooth_noise(p * 3.0) * 2.0));
    var specks = 0.0;
    for (var i = 0; i < 2; i++) {
        let g = p * (11.0 + 13.0 * f32(i)) + f32(i) * 17.0;
        let cell = floor(g);
        let r = chance(cell);
        let d = distance(fract(g), vec2(0.25 + 0.5 * chance(cell + 7.0), 0.25 + 0.5 * chance(cell + 13.0)));
        specks += step(0.62, r) * smoothstep(0.24 * r, 0.10 * r, d) * (r - 0.4);
    }
    return textureSampleLevel(bloom_tex, samp, uv, 0.0).rgb * (smears * 0.35 + specks * 0.9) * post.lens.z;
}
/// How bright it is around a place, on the scale of an eye.
fn near_level(uv: vec2<f32>, own: f32, pixel: vec2<f32>) -> f32 {
    var sum = own; var weights = 1.0;
    let turn = hash(pixel) * 6.283;
    for (var i = 0; i < 20; i++) {
        let a = f32(i) * 2.39996 + turn;
        let o = vec2(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 20.0) * post.size.y * 0.09 / post.size.xy;
        let l = log2(max(dot(s(uv + o), vec3(0.2126, 0.7152, 0.0722)) * post.exposure, 0.0005));
        // Across a strong edge there is other light, which would leave a halo.
        let w = exp(-abs(l - own) * 0.45);
        sum += l * w; weights += w;
    }
    return sum / weights;
}

/// 1 on the edge of a thing. Compares direction, object and distance of the pixels around.
fn edge(at: vec2<i32>, wide: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(pre_tex)) - 1;
    let w = max(i32(round(wide * 0.5)), 1);
    let mid = textureLoad(pre_tex, at, 0);
    let z = distance_in(at);
    var e = 0.0;
    var inner = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.7854;
        let q = clamp(at + vec2<i32>(round(vec2(cos(a), sin(a)) * f32(w))), vec2(0), size);
        let o = textureLoad(pre_tex, q, 0);
        let oz = distance_in(q);
        // Both are leaves of a tree or blades of grass. The sky has the number 0 as well, but is far away.
        if (o.a + mid.a == 0.0 && max(z, oz) < 2000.0) { continue; }
        // The line lies on the nearer thing only, so it doesn't get twice as wide.
        if (oz < z * 0.98 && abs(o.a - mid.a) > 0.001) { continue; }
        let step = saturate((abs(oz - z) / z - 0.04) * 12.0);
        let turn = smoothstep(0.35, 0.7, distance(o.xyz * 2.0 - 1.0, mid.xyz * 2.0 - 1.0));
        let other = select(0.0, 1.0, abs(o.a - mid.a) > 0.001 && (oz > z * 1.01 || turn > 0.2));
        // Small parts far away would turn into a mess of lines, so there only whole things get one.
        inner = max(inner, max(step * smoothstep(0.02, 0.10, abs(oz - z) / z), turn * 0.8));
        e = max(e, max(other, step * smoothstep(0.6, 1.5, abs(oz - z))));
    }
    return max(e * smoothstep(140.0, 40.0, z), inner * smoothstep(24.0, 9.0, z));
}

/// How much of the line of colour lies here that something nearer throws to one side, as in a print whose colours slipped.
fn slipped(at: vec2<f32>, z: f32, way: f32) -> f32 {
    var sum = vec2(0.0);
    for (var i = 0; i < 4; i++) {
        // As far away as the line is wide, and halfway, so that thin things throw a whole one. Two looks half a pixel apart make its edge smooth.
        let o = distance_at(at + vec2(f32(i >> 1u) * 0.7 - 0.35 - way * (1.0 - 0.5 * f32(i & 1)), 0.0));
        sum[i & 1] += 0.5 * step(0.3 + 0.03 * o, z - o) * smoothstep(22.0, 9.0, o);
    }
    return max(sum.x, sum.y);
}

/// How hard a pen presses here. It changes slowly along the line, and sometimes the pen lifts.
fn pressed(at: vec2<f32>, way: f32, other: f32) -> f32 {
    let k = post.edge_right.w;
    if (k <= 0.0) { return 1.0; }
    // It hardly changes across the line, or dots would come loose from it. Finer where things are smaller, so that the pattern belongs to the thing and not to the screen.
    var near = distance_at(at);
    for (var i = 0; i < 4; i++) { near = min(near, distance_at(at + vec2(way * (f32(i >> 1u) + 0.5) * 1.05 * select(-1.0, 1.0, (i & 1) == 1), 0.0))); }
    // In steps, because the smallest change of it would tear the line.
    near = exp2(floor(log2(clamp(near, 0.5, 12.0)) * 1.5) / 1.5);
    let p = (at / post.size.y) * near * vec2(1.2, 14.0) + other;
    let n = 0.65 * wave(p) + 0.35 * wave(p * 2.7 + 9.0);
    return mix(1.0, 1.45 * smoothstep(0.30, 0.78, n), k);
}
fn wave(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), u.x), u.y);
}

fn hash(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

// Lines around things, drawn before the picture is made larger so that they turn out smooth.
@fragment fn fs_lines(v: V) -> @location(0) vec4<f32> {
    let wide = post.outline * f32(textureDimensions(pre_tex).y) / 1080.0;
    return vec4(post.outline_color.rgb, edge(vec2<i32>(v.pos.xy), wide) * post.outline_color.a);
}

@fragment fn fs_final(v: V) -> @location(0) vec4<f32> {
    var at = v.pos.xy;
    var uv = v.uv;
    if (post.pixel > 1.5) {
        // Big pixels: everything in a block looks like its middle.
        at = (floor(at / post.pixel) + 0.5) * post.pixel;
        uv = at / post.size.xy;
    }
    if (MORE && post.more.y > 0.0 && abs(v.uv.y - 0.5) > 0.5 - post.more.y) { return vec4(0.0, 0.0, 0.0, 1.0); }
    let curved = MORE && post.lens.w != 0.0;
    if (curved) { uv = bent(uv); at = uv * post.size.xy; }
    var c = textureLoad(src, vec2<i32>(min(at, post.size.xy - 1.0)), 0).rgb;
    if (curved) { c = s(uv); }
    if (post.size.z > 0.0 && !curved) {
        // Brings back a little of what is lost between small pixels, never beyond the pixels around.
        let p = vec2<i32>(v.pos.xy); let most = vec2<i32>(post.size.xy) - 1;
        let n = textureLoad(src, max(p - vec2(0, 1), vec2(0)), 0).rgb; let s1 = textureLoad(src, min(p + vec2(0, 1), most), 0).rgb;
        let w = textureLoad(src, max(p - vec2(1, 0), vec2(0)), 0).rgb; let e = textureLoad(src, min(p + vec2(1, 0), most), 0).rgb;
        let low = min(c, min(min(n, s1), min(w, e))); let high = max(c, max(max(n, s1), max(w, e)));
        c = clamp(c + (c * 4.0 - n - s1 - w - e) * post.size.z, low, high);
    }
    let q = uv - 0.5;
    if (post.fringe > 0.0) {
        let o = q * dot(q, q) * post.fringe * 0.03;
        c = vec3(s(uv + o).r, c.g, s(uv - o).b);
    }
    if (post.outline > 0.0 && post.size.w > 0.5) {
        let wide = max(post.outline * post.size.y / 1080.0, post.pixel);
        c = mix(c, post.outline_color.rgb, edge(vec2<i32>(min(at, post.size.xy - 1.0)), wide) * post.outline_color.a);
    }
    let around = textureSampleLevel(bloom_tex, samp, uv, 0.0).rgb;
    // The halo falls on what is darker, as through a soft lens, and leaves pale things clear. With one, the glow does so too.
    let own = dot(c, vec3(0.3, 0.6, 0.1)) * post.exposure;
    c += around * (post.bloom / (1.0 + min(post.adapt.y * 4.0, 1.0) * 4.0 * own) + post.adapt.y / (1.0 + 6.0 * own));
    if (MORE) {
        c += textureSampleLevel(stray_tex, samp, uv, 0.0).rgb;
        if (post.lens.z > 0.0) { c += dirt(uv); }
    }
    c *= post.exposure * v.level;
    if (MORE && post.grade.x > 0.0) {
        let own = log2(max(dot(s(uv), vec3(0.2126, 0.7152, 0.0722)) * post.exposure, 0.0005));
        // Dark places are lifted and bright ones lowered towards a middle grey, as a whole, so that what is in them stays clear.
        let away = clamp(near_level(uv, own, v.pos.xy) + 2.2, -5.0, 4.0);
        c *= exp2(-away * 0.55 * post.grade.x);
    }
    c *= 1.0 - post.vignette * smoothstep(0.12, 0.62, dot(q, q));
    c *= vec3(1.0 + 0.16 * post.warmth, 1.0, 1.0 - 0.16 * post.warmth);
    if (MORE) { c *= vec3(1.0 - 0.07 * post.more.x, 1.0 + 0.10 * post.more.x, 1.0 - 0.07 * post.more.x); }
    let grey = dot(c, vec3(0.2126, 0.7152, 0.0722));
    let bright = smoothstep(0.0, 0.7, grey / (grey + 0.25));
    c *= mix(post.dark_tint.rgb, post.light_tint.rgb, bright);
    // Contrast turns around a middle grey, so the picture doesn't get darker or lighter.
    c = 0.18 * pow(max(c, vec3(0.0)) / 0.18, vec3(post.contrast));
    c = max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, post.saturation), vec3(0.0));
    if (MORE && post.grade.y != 0.0) {
        let high = max(c.r, max(c.g, c.b));
        let pale = 1.0 - (high - min(c.r, min(c.g, c.b))) / max(high, 1e-4);
        c = max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, 1.0 + post.grade.y * pale), vec3(0.0));
    }
    var o: vec3<f32>;
    if (post.tone < 0.5) { o = saturate(c); }
    else if (post.tone < 1.5) {
        // Bright colours lean towards white a little instead of clipping to flat orange.
        let peak = max(c.r, max(c.g, c.b));
        o = film(mix(c, vec3(peak), 0.10 * smoothstep(1.5, 8.0, peak)));
    }
    else if (post.tone < 2.5) { o = natural(c); }
    else { o = neutral(c); }
    o = select(1.055 * pow(o, vec3(1.0 / 2.4)) - 0.055, o * 12.92, o <= vec3(0.0031308));
    if (MORE) { o = saturate(pow(max(o + post.grade.w * (1.0 - o), vec3(0.0)), vec3(post.grade.z))); }
    if (post.edge_left.w > 0.0) {
        let z = distance_at(at);
        let way = max(post.edge_left.w * post.size.y / 1080.0, post.pixel);
        // Each side swells and thins out by itself.
        o = mix(o, post.edge_right.rgb, slipped(at, z, way * pressed(at, way, 0.0)));
        o = mix(o, post.edge_left.rgb, slipped(at, z, -way * pressed(at, way, 47.0)));
    }
    if (post.levels > 1.5) {
        // Few colours, with a pattern of dots in between.
        let p = vec2<u32>(floor(v.pos.xy / max(post.pixel, 1.0))) & vec2(3u);
        var bayer = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
        let d = (bayer[p.y * 4u + p.x] + 0.5) / 16.0 - 0.5;
        o = saturate(floor(o * (post.levels - 1.0) + 0.5 + d * 0.8) / (post.levels - 1.0));
        return vec4(o, 1.0);
    }
    let frame_no = floor(post.time * 24.0) % 97.0;
    // Half a step of noise hides banding in the dark.
    let n = hash(v.pos.xy + 5.588 * frame_no) - 0.5;
    let g = hash(v.pos.yx * 1.37 + 11.3 * frame_no) - 0.5;
    return vec4(o + n / 200.0 + g * post.grain * 0.16 * (1.0 - 0.6 * o.g), 1.0);
}
