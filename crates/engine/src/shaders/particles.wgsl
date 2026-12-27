// Embers and dust. Their paths are worked out from the time alone, so nothing is stored or updated.
struct P { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec3<f32> };

fn rnd(n: u32) -> vec4<f32> {
    var v = vec4(n, n ^ 0x9e3779b9u, n * 31u + 7u, n * 131u + 77u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v = v ^ (v >> vec4(16u));
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return vec4<f32>(v & vec4(0xffffffu)) / 16777215.0;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> P {
    let corner = vec2(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let r = rnd(i * 2u);
    let r2 = rnd(i * 2u + 1u);
    let time = eye.cam.w;
    var pos: vec3<f32>; var size: f32; var color: vec3<f32>; var stretch = vec2(1.0);
    let sources = u32(frame.misc.z);
    if (i >= 1500u) {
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
    return P(eye.view_proj * vec4(pos + off, 1.0), corner, color);
}

@fragment fn fs(p: P) -> @location(0) vec4<f32> {
    let d = saturate(1.0 - dot(p.uv, p.uv));
    return vec4(p.color * d * d, 0.0);
}
