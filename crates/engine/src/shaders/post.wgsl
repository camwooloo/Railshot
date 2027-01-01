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
};
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var<uniform> post: Post;
@group(0) @binding(4) var depth_tex: texture_depth_2d;
@group(0) @binding(5) var pre_tex: texture_2d<f32>;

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
    var c = textureLoad(src, vec2<i32>(min(at, post.size.xy - 1.0)), 0).rgb;
    if (post.size.z > 0.0) {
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
    c *= post.exposure * v.level;
    c *= 1.0 - post.vignette * smoothstep(0.12, 0.62, dot(q, q));
    c *= vec3(1.0 + 0.16 * post.warmth, 1.0, 1.0 - 0.16 * post.warmth);
    let grey = dot(c, vec3(0.2126, 0.7152, 0.0722));
    let bright = smoothstep(0.0, 0.7, grey / (grey + 0.25));
    c *= mix(post.dark_tint.rgb, post.light_tint.rgb, bright);
    // Contrast turns around a middle grey, so the picture doesn't get darker or lighter.
    c = 0.18 * pow(max(c, vec3(0.0)) / 0.18, vec3(post.contrast));
    c = max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, post.saturation), vec3(0.0));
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
