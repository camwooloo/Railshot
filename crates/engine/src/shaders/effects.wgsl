// Effects that work on the first pass: hidden light near surfaces at half size, and light shafts at a quarter.
@group(1) @binding(3) var shadow_map: texture_depth_2d_array;
@group(1) @binding(4) var shadow_samp: sampler_comparison;
@group(2) @binding(0) var depth_tex: texture_depth_2d;
@group(2) @binding(1) var normal_tex: texture_2d<f32>;
@group(2) @binding(2) var src: texture_2d<f32>;
@group(1) @binding(5) var soft: sampler;

override SLICES: i32 = 2;
override STEPS: i32 = 4;
override AIR_STEPS: i32 = 14;
/// Mist in drifting patches.
override PATCHES: bool = false;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4(p * 2.0 - 1.0, 0.0, 1.0), vec2(p.x, 1.0 - p.y));
}

fn far_at(uv: vec2<f32>) -> f32 {
    let p = clamp(vec2<i32>(uv * frame.screen.xy), vec2(0), vec2<i32>(frame.screen.xy) - 1);
    return 0.05 / max(textureLoad(depth_tex, p, 0), 1e-6);
}
/// The middle of the pixel that `far_at` reads there. Without it, flat walls seem to have steps.
fn middle(uv: vec2<f32>) -> vec2<f32> { return (floor(uv * frame.screen.xy) + 0.5) * frame.screen.zw; }
/// Place in front of the camera: x to the right, y up, z away.
fn place(uv: vec2<f32>, z: f32) -> vec3<f32> {
    return vec3((uv * 2.0 - 1.0) * vec2(frame.right.w, -frame.up.w), 1.0) * z;
}
fn noise(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

/// Ground truth ambient occlusion (Jimenez and others, 2016): for some directions, how high is the horizon?
@fragment fn fs_occlusion(v: V) -> @location(0) vec4<f32> {
    let z = far_at(v.uv);
    if (z > 900.0) { return vec4(1.0, z, 0.0, 0.0); }
    let here = middle(v.uv);
    let p = place(here, z);
    let world_n = textureLoad(normal_tex, vec2<i32>(v.uv * frame.screen.xy), 0).xyz * 2.0 - 1.0;
    let forward = cross(frame.up.xyz, frame.right.xyz);
    let n = normalize(vec3(dot(world_n, frame.right.xyz), dot(world_n, frame.up.xyz), dot(world_n, forward)));
    let view = -normalize(p);
    let reach = 1.1;
    // Radius on the screen, and never so large that far samples miss everything.
    let radius = min(reach / z / vec2(frame.right.w, frame.up.w) * 0.5, vec2(0.22, 0.35));
    let cell = vec2<u32>(v.pos.xy) & vec2(3u);
    let turn = f32((cell.x + cell.y * 5u) * 7u % 16u) / 16.0;
    let shift = f32((cell.x * 3u + cell.y * 11u) % 16u) / 16.0;
    var light = 0.0;
    for (var s = 0; s < SLICES; s++) {
        let angle = (f32(s) + turn) * PI / f32(SLICES);
        let dir = vec2(cos(angle), sin(angle));
        let along = vec3(dir, 0.0);
        let axis = normalize(cross(along, view));
        let flat_n = n - axis * dot(n, axis);
        let len = max(length(flat_n), 0.0001);
        let tangent = cross(view, axis);
        let bend = sign(dot(tangent, flat_n)) * acos(clamp(dot(flat_n, view) / len, -1.0, 1.0));
        var high = vec2(-1.0);
        for (var side = 0; side < 2; side++) {
            let to = select(-1.0, 1.0, side == 0);
            for (var i = 0; i < STEPS; i++) {
                var k = (f32(i) + 0.3 + 0.7 * shift) / f32(STEPS);
                k = k * k + 0.004;
                // At least to the next pixel but one, because a pixel can't hide itself.
                let step = vec2(dir.x, -dir.y) * radius * k * frame.screen.xy;
                let uv = middle(here + step * max(1.0, 2.0 / length(step)) * to * frame.screen.zw);
                if (any(uv < vec2(0.0)) || any(uv > vec2(1.0))) { break; }
                let d = place(uv, far_at(uv)) - p;
                let l2 = dot(d, d);
                let c = dot(d, view) * inverseSqrt(l2 + 1e-8);
                let fade = saturate(l2 / (reach * reach) * 1.4 - 0.4);
                if (side == 0) { high.x = max(high.x, mix(c, -1.0, fade)); } else { high.y = max(high.y, mix(c, -1.0, fade)); }
            }
        }
        // `tangent` points along +dir, so the first side is the positive one.
        let h1 = bend + max(-acos(clamp(high.y, -1.0, 1.0)) - bend, -PI * 0.5);
        let h2 = bend + min(acos(clamp(high.x, -1.0, 1.0)) - bend, PI * 0.5);
        let arc1 = -cos(2.0 * h1 - bend) + cos(bend) + 2.0 * h1 * sin(bend);
        let arc2 = -cos(2.0 * h2 - bend) + cos(bend) + 2.0 * h2 * sin(bend);
        light += len * 0.25 * (arc1 + arc2);
    }
    return vec4(saturate(light / f32(SLICES)), length(p), 0.0, 0.0);
}

/// The pattern above repeats every 4 pixels, so an average over 4 by 4 removes it.
@fragment fn fs_smooth(v: V) -> @location(0) vec4<f32> {
    let at = vec2<i32>(v.pos.xy);
    let size = vec2<i32>(textureDimensions(src));
    let mid = textureLoad(src, at, 0);
    var sum = 0.0; var weights = 0.0;
    for (var y = -2; y < 2; y++) { for (var x = -2; x < 2; x++) {
        let s = textureLoad(src, clamp(at + vec2(x, y), vec2(0), size - 1), 0);
        let w = exp(-abs(s.y - mid.y) / (0.03 * mid.y + 0.01)) + 1e-4;
        sum += s.x * w; weights += w;
    }}
    return vec4(sum / weights, mid.y, 0.0, 0.0);
}

/// Light from things nearby: from each place a few lines go out over the picture, and what they meet in the last picture shines back.
@fragment fn fs_near(v: V) -> @location(0) vec4<f32> {
    let z = far_at(v.uv);
    let here = middle(v.uv);
    let p = place(here, z);
    let dist = length(p);
    if (z > 400.0) { return vec4(0.0, 0.0, 0.0, dist); }
    let forward = cross(frame.up.xyz, frame.right.xyz);
    let n = normalize(textureLoad(normal_tex, vec2<i32>(v.uv * frame.screen.xy), 0).xyz * 2.0 - 1.0);
    let world = eye.cam.xyz + frame.right.xyz * p.x + frame.up.xyz * p.y + forward * p.z;
    let t = normalize(cross(n, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(n.x) > 0.7)));
    let b = cross(n, t);
    let cell = vec2<u32>(v.pos.xy) & vec2(3u);
    let number = (cell.x * 5u + cell.y * 11u + (cell.x ^ cell.y) * 2u) & 15u;
    let reach = min(1.2 + z * 0.12, 6.0);
    var sum = vec3(0.0);
    for (var k = 0u; k < 3u; k++) {
        let i = f32(number + k * 16u) + 0.5;
        let a = i * 2.39996 + frame.shift.w * 1.7;
        let r2 = fract(i / 48.0 + frame.shift.w * 0.618);
        // More lines go straight out than sideways, as light counts more from there.
        let dir = t * cos(a) * sqrt(r2) + b * sin(a) * sqrt(r2) + n * sqrt(1.0 - r2);
        let start = eye.view_proj * vec4(world + n * (0.01 + z * 0.002), 1.0);
        let along = eye.view_proj * vec4(dir, 0.0);
        var last = 0.0;
        for (var j = 0; j < 9; j++) {
            let s = (f32(j) + 0.35 + 0.65 * fract(i * 0.618)) / 9.0;
            let far = reach * s * s;
            let q = start + along * far;
            if (q.w < 0.05) { break; }
            let uv = q.xy / q.w * vec2(0.5, -0.5) + 0.5;
            if (any(uv < vec2(0.0)) || any(uv >= vec2(1.0))) { break; }
            let there = far_at(uv);
            let behind = q.w - there;
            if (behind > 0.0 && behind < (far - last) * 1.5 + 0.1 + there * 0.01) {
                let hit = world + dir * far;
                let m = textureLoad(normal_tex, vec2<i32>(uv * frame.screen.xy), 0).xyz * 2.0 - 1.0;
                let old = frame.prev_view_proj * vec4(hit, 1.0);
                let was = old.xy / old.w * vec2(0.5, -0.5) + 0.5;
                // The backs of things are out of sight, so their light isn't known.
                if (dot(m, dir) < 0.1 && all(was > vec2(0.0)) && all(was < vec2(1.0))) {
                    let c = textureSampleLevel(src, soft, was, 0.0).rgb;
                    sum += min(c, vec3(6.0)) * (1.0 - s * s * 0.5);
                }
                break;
            }
            last = far;
        }
    }
    return vec4(sum / 3.0, dist);
}
@fragment fn fs_near_smooth(v: V) -> @location(0) vec4<f32> {
    let at = vec2<i32>(v.pos.xy);
    let size = vec2<i32>(textureDimensions(src));
    let mid = textureLoad(src, at, 0);
    var sum = vec3(0.0); var weights = 0.0;
    for (var y = -4; y < 4; y++) { for (var x = -4; x < 4; x++) {
        let s = textureLoad(src, clamp(at + vec2(x, y), vec2(0), size - 1), 0);
        let w = exp(-abs(s.w - mid.w) / (0.03 * mid.w + 0.01)) + 1e-4;
        sum += s.rgb * w; weights += w;
    }}
    return vec4(sum / weights, mid.w);
}

fn lit_at(layer: u32, world: vec3<f32>) -> f32 {
    let p = frame.shadow_proj[layer] * vec4(world, 1.0);
    if (p.w <= 0.0) { return 1.0; }
    let c = p.xyz / p.w;
    let uv = c.xy * vec2(0.5, -0.5) + 0.5;
    if (any(uv < vec2(0.0)) || any(uv > vec2(1.0)) || c.z > 1.0) { return 1.0; }
    return textureSampleCompareLevel(shadow_map, shadow_samp, uv, layer, c.z);
}

/// Mist between the camera and what it sees, with the shadows that fall through it.
@fragment fn fs_shafts(v: V) -> @location(0) vec4<f32> {
    let forward = cross(frame.up.xyz, frame.right.xyz);
    let at = v.uv * 2.0 - 1.0;
    let ray = forward + frame.right.xyz * at.x * frame.right.w - frame.up.xyz * at.y * frame.up.w;
    let long = length(ray);
    let dir = ray / long;
    let dist = min(far_at(v.uv) * long, 90.0);
    let strength = frame.effects.w;
    var seen = 1.0;
    var sum = vec3(0.0);
    let shift = noise(v.pos.xy);
    var last = 0.0;
    for (var i = 0; i < AIR_STEPS; i++) {
        // Shorter steps near the camera.
        let k = (f32(i) + 1.0) / f32(AIR_STEPS);
        let t = dist * mix(k, k * k, 0.6);
        let len = t - last;
        let p = eye.cam.xyz + dir * (last + len * shift);
        last = t;
        var thick = frame.mist.w * (0.35 + exp(-max(p.y, 0.0) * 0.8));
        if (PATCHES) {
            let drift = p.xz * 0.23 + vec2(eye.cam.w * 0.05, p.y * 0.35 - eye.cam.w * 0.03);
            let n = noise2(drift) * 0.65 + noise2(drift * 2.7 + 11.0) * 0.35;
            thick *= mix(1.0, smoothstep(0.30, 0.72, n) * 2.2, frame.finest.z);
        }
        var light = frame.mist.rgb;
        if (frame.sun_dir.w > 0.5) {
            var open = 1.0;
            for (var c = 0u; c < 3u; c++) {
                let q = (frame.shadow_proj[c] * vec4(p, 1.0)).xyz;
                if (all(abs(q.xy) < vec2(0.96)) && q.z > 0.0 && q.z < 1.0) { open = lit_at(c, p); break; }
            }
            // Mist sends most light on forwards, so shafts are brightest towards the sun.
            let m = dot(dir, frame.sun_dir.xyz);
            light += frame.sun_color.rgb * open * strength * 0.08 * (0.25 + 0.75 / pow(max(1.36 - 1.2 * m, 0.05), 1.5) * 0.3);
        }
        var left = lamps_near(p);
        while (left != 0u) {
            let l = frame.lights[firstTrailingBit(left)];
            left &= left - 1u;
            let d = l.pos_range.xyz - p;
            let d2 = dot(d, d);
            let range2 = l.pos_range.w * l.pos_range.w;
            if (d2 > range2) { continue; }
            let to = d * inverseSqrt(d2);
            let q = d2 / range2;
            var power = (1.0 - q * q) / (d2 + 0.12);
            if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-to, l.dir_cos.xyz)) * 0.45; }
            if (power <= 0.0005) { continue; }
            if (l.extra.y > 0.5 && l.color_kind.w > 0.5) { power *= lit_at(u32(l.extra.y) - 1u, p); }
            light += l.color_kind.rgb * power * 0.05 * strength;
        }
        let through = exp(-thick * len);
        sum += light * seen * (1.0 - through);
        seen *= through;
    }
    return vec4(sum, seen);
}
@fragment fn fs_shafts_smooth(v: V) -> @location(0) vec4<f32> {
    let at = vec2<i32>(v.pos.xy);
    let size = vec2<i32>(textureDimensions(src));
    let mid = far_at(v.uv);
    var edge = false;
    var sum = vec4(0.0); var weights = 0.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let q = clamp(at + vec2(x, y), vec2(0), size - 1);
        let z = far_at((vec2<f32>(q) + 0.5) / vec2<f32>(size));
        let w = exp(-abs(z - mid) / (0.08 * mid + 0.02)) + 1e-4;
        sum += textureLoad(src, q, 0) * w; weights += w;
        edge = edge || (max(abs(x), abs(y)) < 2 && abs(min(z, 90.0) - min(mid, 90.0)) > 0.05 * min(mid, 90.0) + 0.05);
    }}
    let c = sum / weights;
    // Below zero tells that something near ends here, so that only such places need care when this is put on the picture.
    return vec4(c.rgb, select(c.w, -max(c.w, 1e-4), edge));
}
