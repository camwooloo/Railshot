@group(1) @binding(0) var tex_a: texture_2d_array<f32>;
@group(1) @binding(1) var tex_b: texture_2d_array<f32>;
@group(1) @binding(2) var samp: sampler;
@group(1) @binding(3) var shadow_map: texture_depth_2d;
@group(1) @binding(4) var shadow_samp: sampler_comparison;

const PI = 3.14159265;

struct V {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) local: vec3<f32>,
    @location(5) @interpolate(flat) inst: u32,
    @location(6) @interpolate(flat) mat: u32,
    @location(7) @interpolate(flat) color: u32,
};

@vertex fn vs(
    @builtin(instance_index) i: u32,
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32,
) -> V {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    let bitangent = cross(normal, tangent);
    var v: V;
    v.world = o.pos.xyz + rotate(o.rot, pos * s);
    v.clip = frame.view_proj * vec4(v.world, 1.0);
    v.normal = rotate(o.rot, normalize(normal / s));
    v.tangent = rotate(o.rot, normalize(tangent * s));
    // Parts of an imported model bring their own material and colour.
    v.mat = select(o.tag.x, (part >> 24u) & 15u, part != 0u);
    v.color = select(part, o.tag.w, part == 0u || o.tag.w != 0u);
    let tile = frame.materials[v.mat].x;
    v.uv = uv * vec2(length(tangent * s), length(bitangent * s)) / tile + o.pos.w * vec2(0.37, 0.71);
    v.local = pos * s;
    v.inst = i;
    return v;
}

fn shadow(world: vec3<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    let slope = 1.0 - saturate(dot(n, l));
    let p = frame.shadow_proj * vec4(world + n * (0.012 + 0.03 * slope), 1.0);
    if (p.w <= 0.0) { return 0.0; }
    let c = p.xyz / p.w;
    let uv = c.xy * vec2(0.5, -0.5) + 0.5;
    if (any(uv < vec2(0.0)) || any(uv > vec2(1.0))) { return 0.0; }
    let t = frame.misc.w * 1.25;
    let z = c.z - 0.00006;
    var sum = textureSampleCompareLevel(shadow_map, shadow_samp, uv, z) * 2.0;
    sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(t, 0.4 * t), z);
    sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(-t, -0.4 * t), z);
    sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(-0.4 * t, t), z);
    sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(0.4 * t, -t), z);
    return sum / 6.0;
}

// What metal reflects: a dark room with one soft lamp, a cool side and the glow.
fn surroundings(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec3<f32> {
    var c = frame.ambient.rgb * (0.55 + 0.45 * r.y) * 1.6;
    let count = u32(frame.misc.y);
    let sharp = mix(26.0, 2.0, sqrt(rough));
    for (var i = 0u; i < count; i++) {
        let l = frame.lights[i];
        let d = l.pos_range.xyz - world;
        let dist2 = dot(d, d);
        let k = exp2(sharp * (dot(r, d * inverseSqrt(dist2)) - 1.0));
        c += l.color_kind.rgb * k * 0.035 / (1.0 + 0.25 * dist2);
    }
    return c;
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let o = instances[v.inst];
    let mat_id = v.mat;
    let mat = frame.materials[mat_id];
    let a = textureSample(tex_a, samp, v.uv, mat_id);
    let b = textureSample(tex_b, samp, v.uv, mat_id);

    var ng = normalize(v.normal);
    let t = normalize(v.tangent - ng * dot(ng, v.tangent));
    let nt = (b.xy * 2.0 - 1.0) * mat.w;
    var n = normalize(ng + t * nt.x + cross(ng, t) * nt.y);

    var albedo = a.rgb;
    if (v.color != 0u) {
        let bright = dot(a.rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[mat_id].x;
        albedo = unpack(v.color) * clamp(bright, 0.3, 1.5);
    }
    var rough = b.z;
    var cavity = b.w;
    var metal = mat.y;

    // Raised edges are worn bright and catch the light, as on real things.
    let half = o.scale_glow.xyz * 0.5;
    if (o.tag.y != 0u) {
        var e: f32;
        var toward: vec3<f32>;
        if (o.tag.y == 1u) {
            let d = half - abs(v.local);
            let ln = abs(d);
            // The nearest edge is the second smallest distance, the smallest is this face.
            if (ln.x <= ln.y && ln.x <= ln.z) { toward = select(vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0), ln.y < ln.z); e = min(ln.y, ln.z); }
            else if (ln.y <= ln.z) { toward = select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), ln.x < ln.z); e = min(ln.x, ln.z); }
            else { toward = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), ln.x < ln.y); e = min(ln.x, ln.y); }
            toward *= sign(v.local);
        } else {
            let r = length(v.local.xz);
            let side = half.x - r;
            let cap = half.y - abs(v.local.y);
            if (side < cap) { toward = vec3(0.0, sign(v.local.y), 0.0); e = cap; }
            else { toward = vec3(v.local.x, 0.0, v.local.z) / max(r, 0.001); e = side; }
        }
        let size = min(min(half.x, half.y), half.z);
        let bevel = min(0.014, size * 0.25);
        let pixel = fwidth(e);
        let round_off = (1.0 - smoothstep(0.0, bevel + pixel, e)) * bevel / (bevel + pixel);
        n = normalize(n + rotate(o.rot, toward) * round_off * 0.9);
        let wear = (1.0 - smoothstep(bevel * 0.2, bevel * (0.7 + 1.6 * cavity), e + (a.g - 0.1) * bevel)) * mat.z * bevel / (bevel + pixel * 0.5);
        albedo = mix(albedo, max(albedo * 2.6, vec3(0.30, 0.285, 0.265) * mix(0.55, 1.6, metal)), wear * 0.75);
        rough = mix(rough, max(rough * 0.8, 0.27), wear);
        cavity = mix(cavity, 1.0, wear);
    }

    // Keep tiny highlights from sparkling far away.
    let dn = fwidth(n);
    rough = clamp(sqrt(rough * rough + min(dot(dn, dn) * 0.35, 0.18)), 0.14, 0.9);

    let to_cam = frame.cam.xyz - v.world;
    let dist = length(to_cam);
    let view = to_cam / dist;
    let nv = max(abs(dot(n, view)), 0.02);
    let f0 = mix(vec3(0.04), albedo, metal);
    let diffuse = albedo * (1.0 - metal) / PI;
    let alpha = rough * rough;
    let a2 = alpha * alpha;

    var c = vec3(0.0);
    let count = u32(frame.misc.y);
    for (var i = 0u; i < count; i++) {
        let l = frame.lights[i];
        let d = l.pos_range.xyz - v.world;
        let dist2 = dot(d, d);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let dir = d * inverseSqrt(dist2);
        let nl = dot(n, dir);
        if (nl <= 0.0) { continue; }
        let q = dist2 / range2;
        let window = saturate(1.0 - q * q);
        var power = window * window / (dist2 + 0.05);
        if (l.color_kind.w > 0.5) {
            let cone = smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz));
            if (cone <= 0.0) { continue; }
            power *= cone;
        }
        if (l.extra.y > 0.5) { power *= shadow(v.world, ng, dir); }
        if (power <= 0.0) { continue; }
        let h = normalize(dir + view);
        let nh = saturate(dot(n, h));
        let vh = saturate(dot(view, h));
        let den = nh * nh * (a2 - 1.0) + 1.0;
        let ndf = a2 / (PI * den * den);
        let vis = 0.5 / mix(2.0 * nl * nv, nl + nv, alpha);
        let fres = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
        c += (diffuse * (1.0 - fres) + fres * min(ndf * vis, 24.0)) * l.color_kind.rgb * power * nl;
    }

    // Corners of the room gather shadow.
    let to_wall = min(v.world - frame.room_min.xyz, frame.room_max.xyz - v.world) + abs(ng) * 2.0;
    let corner = saturate(0.42 + 0.58 * smoothstep(0.0, 1.1, min(min(to_wall.x, to_wall.y), to_wall.z)));
    let occl = mix(0.35, 1.0, cavity) * corner;
    c *= mix(1.0, occl, 0.45);

    let sky = 0.6 + 0.4 * n.y;
    c += frame.ambient.rgb * sky * occl * albedo * (1.0 - metal * 0.7);
    let refl = reflect(-view, n);
    let ab = pow(1.0 - nv, 5.0) * (1.0 - rough * 0.8);
    c += surroundings(v.world, refl, rough) * (f0 * (1.0 - 0.35 * rough) + ab * 0.25) * occl;

    // The element: deep at the edge, mid in the body, hot only in the thinnest line.
    if (a.w > 0.004 && o.scale_glow.w > 0.0) {
        let pulse = 0.88 + 0.12 * sin(frame.cam.w * 1.3 + v.world.y * 3.0 + v.world.x * 2.0);
        let g = a.w * pulse;
        let deep = frame.elements[o.tag.z * 3u].rgb;
        let mid = frame.elements[o.tag.z * 3u + 1u].rgb;
        let hot = frame.elements[o.tag.z * 3u + 2u].rgb;
        let e = mix(mix(deep * 0.6, mid * 2.4, smoothstep(0.15, 0.70, g)), hot * 5.0, smoothstep(0.86, 1.0, g));
        c += e * smoothstep(0.0, 0.5, g) * o.scale_glow.w;
    }
    return vec4(air(c, v.world, view, dist), 1.0);
}

// Mist that is thicker near the floor, lit by the lamps it hangs around.
fn air(color: vec3<f32>, world: vec3<f32>, view: vec3<f32>, dist: f32) -> vec3<f32> {
    let low = exp(-max(min(world.y, frame.cam.y), 0.0) * 0.8);
    let k = frame.mist.w * (0.35 + low);
    let seen = exp(-k * dist);
    var lit = frame.mist.rgb * (1.0 - seen);
    let count = u32(frame.misc.y);
    for (var i = 0u; i < count; i++) {
        let l = frame.lights[i];
        // Exact sum of a point light's glow along the line of sight.
        let q = frame.cam.xyz - l.pos_range.xyz;
        let bq = dot(-view, q);
        let s = 1.0 / sqrt(max(dot(q, q) - bq * bq, 0.0) + 0.09);
        var g = s * (atan((dist + bq) * s) - atan(bq * s));
        if (l.color_kind.w > 0.5) {
            let near = frame.cam.xyz - view * clamp(-bq, 0.0, dist);
            let to = normalize(near - l.pos_range.xyz + vec3(0.0, -0.001, 0.0));
            g *= 0.12 + 0.88 * smoothstep(l.dir_cos.w - 0.12, l.extra.x, dot(to, l.dir_cos.xyz));
            g *= 0.22;
        }
        lit += l.color_kind.rgb * g * k * 0.035;
    }
    return color * seen + lit;
}

// Shadow map pass: position only.
@vertex fn vs_shadow(@builtin(instance_index) i: u32, @location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    let o = instances[i];
    return frame.shadow_proj * vec4(o.pos.xyz + rotate(o.rot, pos * o.scale_glow.xyz), 1.0);
}
