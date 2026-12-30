// Embers and dust. Their paths are worked out from the time alone, so nothing is stored or updated.
struct P { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec3<f32>,
    /// 0 for what shines, more for petals.
    @location(2) petal: f32 };

/// Petals tumble down in long curves, in a box that goes along with the camera.
fn petal(corner: vec2<f32>, i: u32) -> P {
    let r = rnd(i * 2u);
    let r2 = rnd(i * 2u + 1u);
    let time = eye.cam.w;
    let span = vec3(18.0, 9.0, 18.0);
    let sway = vec3(sin(time * (0.7 + r2.x) + r.w * 6.3), 0.35 * sin(time * (1.3 + r2.z) + r.x * 6.3), cos(time * (0.6 + r2.y) + r.w * 6.3)) * 0.022;
    let at = r.xyz + vec3(0.045, -0.055 - 0.035 * r.w, 0.018) * time + sway;
    let pos = eye.cam.xyz + (fract(at - eye.cam.xyz / span) - 0.5) * span;
    let turn = time * (1.2 + 2.0 * r2.y) + r.z * 6.283;
    let lean = time * (0.8 + 1.4 * r2.x) + r.x * 6.283;
    let a = vec3(cos(turn), 0.25 * sin(lean), sin(turn));
    let b = normalize(vec3(-sin(turn) * cos(lean), sin(lean), cos(turn) * cos(lean)));
    let n = normalize(cross(a, b));
    let dist = max(distance(pos, eye.cam.xyz), 0.01);
    let size = mix(0.010, 0.017, r2.z);
    let shown = max(size, dist * 0.0008);
    // Thin: light from behind shines through.
    let sun = frame.sun_color.rgb * frame.sun_dir.w / 3.14159 * mix(0.55, 1.0, abs(dot(n, frame.sun_dir.xyz)));
    let light = sun * 0.8 + frame.sky_horizon.rgb * 0.45 + frame.ambient.rgb;
    let color = mix(vec3(0.96, 0.52, 0.64), vec3(1.0, 0.86, 0.90), r.y) * light;
    let there = step(r2.w, -frame.weather.z * 0.14) * smoothstep(0.35, 1.0, dist) * (size * size) / (shown * shown);
    return P(eye.view_proj * vec4(pos + (a * corner.x * 0.72 + b * corner.y) * shown * step(0.001, there), 1.0), corner, color, there);
}

fn rnd(n: u32) -> vec4<f32> {
    var v = vec4(n, n ^ 0x9e3779b9u, n * 31u + 7u, n * 131u + 77u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v = v ^ (v >> vec4(16u));
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return vec4<f32>(v & vec4(0xffffffu)) / 16777215.0;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> P {
    let corner = vec2(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    if (i >= 1500u && frame.weather.z < 0.0 && frame.weather.z > -5.0) { return petal(corner, i); }
    let r = rnd(i * 2u);
    let r2 = rnd(i * 2u + 1u);
    let time = eye.cam.w;
    var pos: vec3<f32>; var size: f32; var color: vec3<f32>; var stretch = vec2(1.0);
    let sources = u32(frame.misc.z);
    if (i >= 1500u && frame.weather.z < -5.0) {
        // Sparks and flakes of ash that the warm air carries.
        let span = vec3(20.0, 9.0, 20.0);
        let sway = vec3(sin(time * (0.5 + r2.x) + r.w * 6.3), 0.5 * sin(time * (0.9 + r2.z) + r.x * 6.3), cos(time * (0.4 + r2.y) + r.w * 6.3)) * 0.035;
        let at = r.xyz + vec3(0.035, 0.018 + 0.03 * r.w, 0.012) * time + sway;
        pos = eye.cam.xyz + (fract(at - eye.cam.xyz / span) - 0.5) * span;
        size = mix(0.0035, 0.0110, r2.z * r2.z);
        let flicker = 0.65 + 0.35 * sin(time * (5.0 + 9.0 * r.w) + r.y * 40.0);
        color = mix(vec3(5.0, 1.0, 0.16), vec3(9.0, 3.6, 0.9), r.y) * flicker * step(r2.w, (-frame.weather.z - 10.0) * 0.10);
        stretch = vec2(1.0, 1.0 + 1.2 * r.w);
    } else if (i >= 1500u) {
        // Rain or snow, in a box that goes along with the camera.
        let snow = frame.weather.z > frame.weather.y;
        let amount = max(frame.weather.y, frame.weather.z);
        let span = select(vec3(22.0, 12.0, 22.0), vec3(18.0, 10.0, 18.0), snow);
        let sway = vec3(sin(time * (0.4 + r2.x) + r.w * 6.3), 0.0, cos(time * (0.5 + r2.y) + r.w * 6.3)) * 0.04;
        let fall = select(vec3(0.05, -0.85 - 0.25 * r.w, 0.03), vec3(0.04, -0.09 - 0.05 * r.w, 0.02), snow);
        let at = r.xyz + fall * time + select(vec3(0.0), sway, snow);
        pos = eye.cam.xyz + (fract(at - eye.cam.xyz / span) - 0.5) * span;
        size = select(0.0016, mix(0.006, 0.013, r2.z), snow);
        stretch = select(vec2(1.0, 90.0), vec2(1.0), snow);
        let sky_light = frame.sky_horizon.rgb * 0.5 + frame.ambient.rgb + frame.sun_color.rgb * 0.1;
        var lit = sky_light;
        for (var k = 0u; k < u32(frame.misc.y); k++) {
            let l = frame.lights[k];
            let d = l.pos_range.xyz - pos;
            lit += l.color_kind.rgb * 0.06 / (dot(d, d) + 0.5);
        }
        color = lit * select(0.5, 1.3, snow) * step(r2.w, amount);
    } else if (i % 3u == 0u && sources > 0u) {
        // Embers rise and swirl away from the glowing stone.
        var g = frame.glows[(i / 3u) % sources];
        let el = u32(g.w / 100.0) * 3u;
        g.w = g.w % 100.0;
        let life = 3.0 + 4.0 * r.x;
        let k = fract(time / life + r.y);
        let ang = r.z * 6.283 + k * (2.0 + 3.0 * r2.x);
        let rad = g.w * (0.35 + 0.5 * r2.y) + k * (0.25 + 0.5 * r.w);
        pos = g.xyz + vec3(cos(ang) * rad, (r2.z - 0.5) * g.w * 1.4 + k * k * 2.2, sin(ang) * rad);
        size = mix(0.0035, 0.009, r2.w * r2.w);
        let fade = smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.55, 1.0, k));
        color = mix(frame.elements[el + 1u].rgb * 5.0, frame.elements[el + 2u].rgb * 9.0, step(0.9, r.w)) * fade;
        stretch = vec2(1.0, 1.6);
    } else {
        // Dust drifts slowly everywhere and only shows where the lamp catches it.
        // Outdoors it stays around the camera.
        let inside = frame.room_max.w > 0.5;
        let span = select(vec3(24.0, 8.0, 24.0), frame.room_max.xyz - frame.room_min.xyz, inside);
        let drift = vec3(sin(time * 0.11 + r.w * 6.283), 0.35 * sin(time * 0.17 + r2.x * 6.283), cos(time * 0.09 + r2.y * 6.283));
        let place = r.xyz + drift * 0.03 + vec3(0.0, -time * 0.004, 0.0);
        pos = select(eye.cam.xyz + (fract(place - eye.cam.xyz / span) - 0.5) * span, frame.room_min.xyz + fract(place) * span, inside);
        size = mix(0.0015, 0.0042, r2.z);
        var lit = frame.ambient.rgb * 0.5;
        let count = u32(frame.misc.y);
        for (var k = 0u; k < count; k++) {
            let l = frame.lights[k];
            let d = l.pos_range.xyz - pos;
            let d2 = dot(d, d);
            var p = 0.05 / (d2 + 0.3);
            if (l.color_kind.w > 0.5) { p *= smoothstep(l.dir_cos.w, l.extra.x, dot(-normalize(d), l.dir_cos.xyz)); }
            lit += l.color_kind.rgb * p;
        }
        color = lit * (0.5 + 0.5 * sin(time * (0.4 + r2.w) + r.x * 30.0)) * frame.misc.x;
    }
    // Never thinner than about a pixel: fade instead, so it does not flicker.
    let dist = max(distance(pos, eye.cam.xyz), 0.01);
    let least = dist * 0.00085;
    let shown = max(size, least);
    color *= (size * size) / (shown * shown) * smoothstep(0.15, 0.6, dist);
    var upward = frame.up.xyz;
    if (i >= 1500u && stretch.y > 2.0) { upward = vec3(-0.05, 1.0, -0.03); }
    let off = frame.right.xyz * corner.x * stretch.x * shown + upward * corner.y * stretch.y * select(shown, size, stretch.y > 2.0);
    return P(eye.view_proj * vec4(pos + off, 1.0), corner, color, 0.0);
}

@fragment fn fs(p: P) -> @location(0) vec4<f32> {
    if (p.petal > 0.0) {
        // Round, narrow at the foot and with a notch in the tip.
        let wide = 0.95 * sqrt(max(1.0 - p.uv.y * p.uv.y, 0.0)) * (0.72 + 0.28 * p.uv.y);
        let tip = 1.0 - 0.55 * saturate(1.0 - abs(p.uv.x) * 2.6);
        let a = smoothstep(0.0, 0.18, wide - abs(p.uv.x)) * smoothstep(0.0, 0.14, tip - p.uv.y) * p.petal;
        return vec4(p.color * mix(0.78, 1.05, p.uv.y * 0.5 + 0.5) * a, a);
    }
    let d = saturate(1.0 - dot(p.uv, p.uv));
    return vec4(p.color * d * d, 0.0);
}
