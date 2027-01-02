// Silk, brocade, velvet and sheer cloth. Only made when something in the scene wears such a cloth, so that nothing else pays for it.
// It stands behind `scene.wgsl` and uses its light, shadows and reflections.

struct Weave {
    rough: vec2<f32>,   // across the long threads and along them
    shine: f32,
    sheen: f32,         // soft light at the edges, as on velvet
    second: vec3<f32>,  // the colour that shows where it turns away from the eye
    sheer: f32,         // how much of a straight look goes through
    threads: f32,       // in one width of the picture
    sparkle: f32,
    two: f32,           // how much of the second colour
    through: f32,       // light that comes through from the other side
};
fn weave() -> Weave {
    return Weave(skin.shade.xy, skin.shade.z, skin.shade.w, skin.line.rgb, skin.line.w, skin.shine.x, skin.shine.y, skin.shine.z, skin.shine.w);
}

/// Light from a place on threads that all run along `d`: a highlight that is long across them.
fn thread_shine(n: vec3<f32>, d: vec3<f32>, view: vec3<f32>, l: vec3<f32>, rough: vec2<f32>, f0: vec3<f32>) -> vec3<f32> {
    let nl = saturate(dot(n, l));
    let nv = max(abs(dot(n, view)), 0.06);
    let h = normalize(l + view);
    let a = max(rough * rough, vec2(0.006));
    let side = cross(n, d);
    let q = vec3(dot(h, side) / a.x, dot(h, d) / a.y, dot(n, h));
    let k = dot(q, q);
    let spread = 1.0 / (PI * a.x * a.y * k * k);
    let vis = 0.5 / mix(2.0 * nl * nv + 0.001, nl + nv, sqrt(a.x * a.y));
    let f = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(view, h)), 5.0);
    return f * min(spread * vis, 24.0) * nl;
}
/// Velvet and fine hairs: bright where the surface turns away.
fn soft_edge(nv: f32, much: f32) -> f32 { return much * pow(1.0 - nv, 2.6); }

/// Tiny mirrors, each in a cell of its own, that flash when they face just right.
fn flecks(uv: vec2<f32>, n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, h: vec3<f32>) -> f32 {
    let p = uv * 260.0;
    let wide = max(fwidth(p).x, fwidth(p).y);
    let cell = floor(p);
    let r = vec3(hash2(cell), hash2(cell + 57.0), hash2(cell + 113.0));
    let at = fract(p) - 0.5 - (r.xy - 0.5) * 0.5;
    let own = normalize(n + (t * (r.x - 0.5) + b * (r.y - 0.5)) * 1.3);
    let spot = smoothstep(0.30 + wide * 0.5, 0.10, length(at));
    return step(0.55, r.z) * spot * pow(saturate(dot(own, h)), 60.0) * saturate(1.6 - wide * 0.7);
}

fn cloth_light(v: V, front: bool, see_through: bool) -> vec4<f32> {
    let w = weave();
    let uv = v.uv;
    let a = textureSampleBias(skin_color, skin_samp, uv, frame.shift.z - 0.5);
    let fine = textureSampleBias(skin_fine, skin_samp, uv, frame.shift.z - 0.5);
    let extra = textureSampleBias(skin_extra, skin_samp, uv, frame.shift.z);
    var albedo = a.rgb;
    if (v.color != 0u) { albedo *= unpack(v.color); }
    let metal = extra.w;

    var ng = normalize(v.normal);
    if (!front) { ng = -ng; }
    let to_cam = eye.cam.xyz - v.world;
    let dist = length(to_cam);
    let view = to_cam / dist;
    // At the edge of a fold a corner may already look away. That would show as a row of teeth.
    let away = dot(ng, view);
    if (away < 0.0) { ng = select(normalize(ng - view * (away - 0.02)), -ng, see_through); }
    let t = normalize(v.tangent - ng * dot(ng, v.tangent) + vec3(1e-6, 0.0, 0.0));
    let b = cross(ng, t);
    let pixel = v.clip.xy;

    // Small wrinkles that no point of the cloth is fine enough for, and the threads themselves from nearby.
    let near = saturate(1.6 - dist * 0.16);
    var bend = (fine.xy * 2.0 - 1.0) * skin.normal_strength;
    if (v.mat == 1u) { bend.y = -bend.y; }
    if (w.threads > 0.0) {
        let q = uv * w.threads;
        let wide = fwidth(q);
        let thread = woven(q, max(wide.x, wide.y));
        bend += thread.xy * 0.28;
        albedo *= mix(1.0, thread.z, 0.5);
    }
    if (near > 0.0) { bend += creases(uv * 9.0) * 0.050 * near; }
    let n = normalize(ng + t * bend.x + b * bend.y);
    // Where a pattern is woven in, its threads run across those of the ground. The picture says where, in the place of the roughness.
    let pattern = fine.z;
    let d = normalize(mix(b, t, smoothstep(0.35, 0.65, pattern)) + n * 0.0);
    let thread_way = normalize(d - n * dot(n, d));
    let nv = saturate(dot(n, view));
    // Silk of two colours changes from one to the other as it turns.
    albedo = mix(albedo, w.second, w.two * pow(1.0 - nv, 1.5));

    let dn = fwidth(n);
    var rough = clamp(w.rough * mix(1.0, 0.80, pattern), vec2(0.06), vec2(1.0));
    rough = sqrt(rough * rough + min(dot(dn, dn) * 0.30, 0.12));
    let f0 = mix(mix(vec3(0.07), albedo * 1.2 + 0.03, 0.65) * w.shine, albedo, metal);
    // What threads give back at once doesn't go into them.
    let body = albedo * (1.0 - metal) * (1.0 - 0.42 * min(w.shine, 1.0));

    var occl = fine.w;
    if (OCCLUSION) { occl *= mix(1.0, near_occlusion(pixel, dist), min(frame.effects.x, 1.0)); }
    let air_light = around_at(v.world, n + view * 0.3);
    var around = from_way(air_light, n) * occl;
    let behind = from_way(air_light, -n);
    var soft_light = around * (1.0 - w.through * 0.5) + behind * w.through * 0.5;

    // What it mirrors is drawn out across the threads, so look to three sides.
    let side = cross(n, thread_way);
    var mirrored = vec3(0.0);
    for (var i = -1; i <= 1; i++) {
        let m = normalize(n + side * f32(i) * rough.x * 0.55);
        mirrored += reflected(v.world, m, reflect(-view, m), sqrt(rough.x * rough.y) * 0.9 + 0.08, view) * select(0.27, 0.46, i == 0);
    }
    let edge = f0 + (max(vec3(1.0 - sqrt(rough.x * rough.y)) * 0.55, f0) - f0) * pow(1.0 - nv, 5.0);
    var shine = mirrored * edge * occl;

    var direct = vec3(0.0);
    var clear_sun = 1.0;
    if (frame.sun_dir.w > 0.5) {
        let l = frame.sun_dir.xyz;
        let nl = dot(n, l);
        // Only as far from the cloth as its own folds need.
        clear_sun = sun_shadow(v.world + l * 0.012, select(-ng, ng, dot(ng, l) > 0.0), pixel);
        let sun = frame.sun_color.rgb * clear_sun;
        direct += sun / PI * (saturate(nl) + w.through * (saturate(-nl) * 0.8 + 0.12));
        shine += thread_shine(n, thread_way, view, l, rough, f0) * sun;
        if (w.sparkle > 0.0) { shine += sun * flecks(uv, n, t, b, normalize(l + view)) * w.sparkle * 6.0; }
    }
    var left = lamps_near(v.world);
    while (left != 0u) {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let l = frame.lights[i];
        let way = l.pos_range.xyz - v.world;
        let dist2 = dot(way, way);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let dir = way * inverseSqrt(dist2);
        let q = dist2 / range2;
        let window = saturate(1.0 - q * q);
        var power = window * window / (dist2 + 0.05);
        if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        if (power <= 0.0005) { continue; }
        let nl = dot(n, dir);
        let light = l.color_kind.rgb * power * lamp_shadow(l, v.world + dir * 0.012, select(-ng, ng, dot(ng, dir) > 0.0), dir, pixel);
        direct += light / PI * (saturate(nl) + w.through * (saturate(-nl) * 0.8 + 0.12));
        shine += thread_shine(n, thread_way, view, dir, rough, f0) * light;
        if (w.sparkle > 0.0) { shine += light * flecks(uv, n, t, b, normalize(dir + view)) * w.sparkle * 6.0; }
    }

    // Who wears it is lit for the scene, see `drawn_light`, so the cloth has to go along.
    var lift = 1.0;
    if (frame.figures.x > 0.0) {
        let all = grey_of(from_way(air_light, vec3(0.0))) + grey_of(frame.sun_color.rgb) * frame.sun_dir.w / PI * 0.7;
        lift = pow(clamp(1.35 / (all + 0.05), 0.4, 8.0), frame.figures.x);
    }
    let total = (soft_light + direct) * lift;
    shine = shine * lift + total * mix(body, vec3(grey_of(body) + 0.04), 0.35) * soft_edge(nv, w.sheen);
    var c = body * total + shine + extra.rgb * skin.glow;
    c = min(c, vec3(60.0));

    if (!see_through) { return vec4(min(air(c, v.world, view, dist, pixel), vec3(5000.0)), 1.0); }
    // The flatter the look, the more threads stand in the way. What is stitched on it hides more.
    let open = pow(w.sheer, 1.0 / max(saturate(abs(dot(ng, view))), 0.14));
    let cover = 1.0 - open * (1.0 - saturate((a.w - 0.5) * 2.0));
    return vec4(air(body * total + extra.rgb * skin.glow, v.world, view, dist, pixel) * cover + min(shine, vec3(8.0)) * mix(0.35, 1.0, cover), cover);
}

@fragment fn fs_cloth(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return cloth_light(v, front, false); }
@fragment fn fs_sheer(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return cloth_light(v, front, true); }
