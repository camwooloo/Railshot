// Ray tracing: exact shadows for every lamp, and reflections of things that are not in the picture.
@group(2) @binding(5) var things: acceleration_structure;
@group(2) @binding(6) var<storage, read> corners: array<f32>;       // 12 numbers for each corner of the shapes
@group(2) @binding(7) var<storage, read> order: array<u32>;         // three corners for each triangle
@group(2) @binding(8) var<storage, read> stretches: array<vec4<u32>>; // first in `order`, first corner, picture + 1, tile size
@group(2) @binding(9) var<storage, read> owners: array<vec4<u32>>;  // for each object: first stretch, picture + 1, tile size
@group(2) @binding(10) var pictures: binding_array<texture_2d<f32>>;

struct Hit { uv: vec2<f32>, normal: vec3<f32>, part: u32, picture: u32 };
/// What is at a place on a triangle.
fn look_up(id: u32, geometry: u32, triangle: u32, bary: vec2<f32>) -> Hit {
    let owner = owners[id];
    let s = stretches[owner.x + geometry];
    let w = vec3(1.0 - bary.x - bary.y, bary);
    var h: Hit;
    var tangent = vec3(0.0);
    for (var k = 0u; k < 3u; k++) {
        let c = (order[s.x + triangle * 3u + k] + s.y) * 12u;
        h.normal += vec3(corners[c + 3u], corners[c + 4u], corners[c + 5u]) * w[k];
        tangent += vec3(corners[c + 6u], corners[c + 7u], corners[c + 8u]) * w[k];
        h.uv += vec2(corners[c + 9u], corners[c + 10u]) * w[k];
        h.part = bitcast<u32>(corners[c + 11u]);
    }
    let scale = instances[id].scale_glow.xyz;
    let size = vec2(length(tangent * scale), length(cross(h.normal, tangent) * scale));
    h.picture = select(owner.y, s.z, s.z != 0u);
    if (h.picture != 0u) {
        let tile = bitcast<f32>(select(owner.z, s.w, s.z != 0u));
        if (!own_picture(h.part)) { h.uv = h.uv * size / tile * vec2(1.0, -1.0); }
    } else {
        let o = instances[id];
        h.uv = h.uv * size / frame.materials[select(o.tag.x, (h.part >> 24u) & 15u, h.part != 0u)].x + o.pos.w * vec2(0.37, 0.71);
    }
    h.normal = rotate(instances[id].rot, normalize(h.normal / scale));
    return h;
}

/// Whether a ray may pass through a hole here, such as between leaves.
fn hole(c: RayIntersection) -> bool {
    let h = look_up(c.instance_custom_data, c.geometry_index, c.primitive_index, c.barycentrics);
    return h.picture != 0u && textureSampleLevel(pictures[h.picture - 1u], samp, h.uv, 1.0).w < 0.5;
}

/// Behind this many leaves it is dark, whatever the holes in them.
const MOST_LEAVES: i32 = 10;

fn ray_noise(pixel: vec2<f32>) -> f32 { return pixel_noise(pixel + 5.588238 * frame.shift.w); }
/// Two directions at right angles to `d`.
fn sideways(d: vec3<f32>) -> mat2x3<f32> {
    let a = normalize(cross(d, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(d.y) > 0.9)));
    return mat2x3(a, cross(d, a));
}
fn start(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return world + n * (0.003 + 0.0006 * distance(world, eye.cam.xyz)); }

/// How much of a lamp can be seen. `size` is its radius in metres, or the tangent of the sun's radius.
fn traced_shadow(world: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, far: f32, size: f32, pixel: vec2<f32>) -> f32 {
    let from_here = start(world, n);
    let side = sideways(dir);
    let wide = select(size / max(far, 0.1), size, far > 9000.0);
    let turn = ray_noise(pixel) * 6.2832;
    let grow = ray_noise(pixel.yx + 17.3);
    var open = 0.0;
    var sent = 0.0;
    for (var i = 0; i < SHADOW_RAYS; i++) {
        // Where the first rays agree there is no soft edge, and more would say the same.
        if (i == 2 && (open == 0.0 || open == sent)) { break; }
        sent += 1.0;
        let a = f32(i) * 2.39996 + turn;
        let r = sqrt((f32(i) + grow) / f32(SHADOW_RAYS)) * wide;
        let d = normalize(dir + side * (vec2(cos(a), sin(a)) * r));
        // Rays that start below the surface say nothing.
        if (dot(d, n) <= 0.0) { continue; }
        var q: ray_query;
        rayQueryInitialize(&q, things, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, 0xffu, 0.0, far, from_here, d));
        var leaves = 0;
        while (rayQueryProceed(&q)) {
            let c = rayQueryGetCandidateIntersection(&q);
            leaves++;
            if (c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && (leaves > MOST_LEAVES || !hole(c))) { rayQueryConfirmIntersection(&q); }
        }
        if (rayQueryGetCommittedIntersection(&q).kind == RAY_QUERY_INTERSECTION_NONE) { open += 1.0; }
    }
    return open / sent;
}

/// What can be seen in a surface, wherever it is.
fn traced_mirror(world: vec3<f32>, n: vec3<f32>, r0: vec3<f32>, rough: f32, pixel: vec2<f32>) -> vec3<f32> {
    var r = r0;
    if (frame.shift.w > 0.0) {
        // Rough surfaces blur what they show, spread over several frames.
        let a = ray_noise(pixel + 31.7) * 6.2832;
        let wide = rough * rough * sqrt(ray_noise(pixel.yx + 5.1)) * 0.8;
        r = normalize(r + sideways(r) * (vec2(cos(a), sin(a)) * wide));
    }
    if (dot(r, n) < 0.005) { r = normalize(r + n * (0.01 - dot(r, n))); }
    var q: ray_query;
    rayQueryInitialize(&q, things, RayDesc(RAY_FLAG_NONE, 0xffu, 0.0, 2000.0, start(world, n), r));
    var leaves = 0;
    while (rayQueryProceed(&q)) {
        let c = rayQueryGetCandidateIntersection(&q);
        leaves++;
        if (c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && (leaves > MOST_LEAVES * 3 || !hole(c))) { rayQueryConfirmIntersection(&q); }
    }
    let hit = rayQueryGetCommittedIntersection(&q);
    if (hit.kind == RAY_QUERY_INTERSECTION_NONE) { return sky(r, false); }

    let id = hit.instance_custom_data;
    let o = instances[id];
    let h = look_up(id, hit.geometry_index, hit.primitive_index, hit.barycentrics);
    let place = world + r * hit.t;
    let m = select(h.normal, -h.normal, dot(h.normal, r) > 0.0);
    let mat_id = select(o.tag.x, (h.part >> 24u) & 15u, h.part != 0u);
    let level = mix(12.0, clamp(log2(1.0 + hit.t) + 1.0 + rough * 8.0, 0.0, 12.0), step(0.5, frame.shading.y));
    var a: vec4<f32>;
    var c = vec3(0.0);
    var metal = 0.0;
    if (h.picture != 0u) {
        a = vec4(textureSampleLevel(pictures[h.picture - 1u], samp, h.uv, level).rgb, 0.0);
        if (o.tag.w != 0u) { a = vec4(a.rgb * unpack(o.tag.w), 0.0); }
    } else {
        a = textureSampleLevel(tex_a, samp, h.uv, mat_id, level);
        metal = frame.materials[mat_id].y;
        let paint = select(h.part, o.tag.w, h.part == 0u || o.tag.w != 0u);
        if (paint != 0u) {
            let bright = dot(a.rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[mat_id].x;
            a = vec4(unpack(paint) * mix(1.0, clamp(bright, 0.3, 1.5), 0.45), a.w);
        }
        if (mat_id == 11u) { c += a.rgb * o.scale_glow.w * 6.0; }
        c += ember(a.w, o, place);
    }
    // Snow and water change little here, so they are left out.
    var light = vec3(0.0);
    if (frame.sun_dir.w > 0.5) {
        let nl = dot(m, frame.sun_dir.xyz);
        if (nl > 0.0) { light += frame.sun_color.rgb * nl * sun_shadow(place, m, pixel); }
    }
    var left = lamps_near(place);
    while (left != 0u) {
        let l = frame.lights[firstTrailingBit(left)];
        left &= left - 1u;
        let d = l.pos_range.xyz - place;
        let dist2 = dot(d, d);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let dir = d * inverseSqrt(dist2);
        let nl = dot(m, dir);
        if (nl <= 0.0) { continue; }
        let k = dist2 / range2;
        let window = saturate(1.0 - k * k);
        var power = window * window / (dist2 + 0.05);
        if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        light += l.color_kind.rgb * power * nl * lamp_shadow(l, place, m, dir, pixel);
    }
    c += a.rgb * (light * (1.0 - metal * 0.4) / PI + (bounced(place, m, -r) * frame.effects.y + frame.ambient.rgb) * (1.0 - metal * 0.4));
    return min(c, vec3(12.0));
}
