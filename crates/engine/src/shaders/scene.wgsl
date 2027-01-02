@group(1) @binding(0) var tex_a: texture_2d_array<f32>;
@group(1) @binding(1) var tex_b: texture_2d_array<f32>;
@group(1) @binding(2) var samp: sampler;
@group(1) @binding(3) var shadow_map: texture_depth_2d_array;
@group(1) @binding(4) var shadow_samp: sampler_comparison;
@group(1) @binding(5) var soft: sampler;
@group(1) @binding(6) var bounce_r: texture_3d<f32>;
@group(1) @binding(7) var bounce_g: texture_3d<f32>;
@group(1) @binding(8) var bounce_b: texture_3d<f32>;
@group(1) @binding(9) var bounce_ok: texture_3d<f32>;
@group(1) @binding(10) var cube: texture_cube<f32>;

@group(2) @binding(0) var occlusion_tex: texture_2d<f32>;
@group(2) @binding(1) var shafts_tex: texture_2d<f32>;
@group(2) @binding(2) var pre_depth: texture_depth_2d;
@group(2) @binding(3) var before: texture_2d<f32>;
@group(2) @binding(4) var near_light_tex: texture_2d<f32>;

/// A material made from pictures.
struct Skin {
    tile: f32, normal_strength: f32, glow: f32,
    kind: f32,         // when drawn as in an anime: 0 cloth, 1 skin, 2 face, 3 hair, 4 metal
    shade: vec4<f32>,  // colour of the shade, w: where it begins
    line: vec4<f32>,   // colour of the ink line, w: width in metres
    shine: vec4<f32>,  // strength and place of the shine, softness of the shade, rim of light
    faces: vec4<f32>,  // how many faces the picture holds, how real it looks, threads across it, folds across it
    //LIVE
};
@group(3) @binding(0) var<uniform> skin: Skin;
@group(3) @binding(1) var skin_color: texture_2d<f32>;  // w: below one half is cut away
@group(3) @binding(2) var skin_fine: texture_2d<f32>;   // direction x and y, roughness, shade in gaps
@group(3) @binding(3) var skin_extra: texture_2d<f32>;  // own light, w: metal
@group(3) @binding(4) var skin_samp: sampler;

// What this version of the shader does. Everything else costs nothing.
override OCCLUSION: bool = false;
override SHAFTS: bool = false;
override MIRROR_STEPS: i32 = 0;
override SHADOW_TAPS: i32 = 8;
override SOFT_SHADOWS: bool = false;
/// Follow rays, and how many for the shadow of each lamp.
override RAYS: bool = false;
override SHADOW_RAYS: i32 = 4;
/// Drawing for a probe: simpler light, and no use of anything that belongs to the screen.
override CAPTURE: bool = false;
/// The material comes from pictures, and parts of them may be cut away.
override PICTURES: bool = false;
/// Grass grows in this scene. Only then the ground needs to know about it.
override GRASS_GROWS: bool = false;
override CUTOUT: bool = false;
/// Some ink line goes around hard edges, or has lines of colour beside it.
override SLIPS: bool = false;
/// Leaves and blossom, which fill the picture and need none of what makes skin, hair, cloth and metal.
override LEAF: bool = false;
/// Some thing here has a finish of its own: another roughness or metal, lacquer, velvet, wax or a play of colours.
override FINISH: bool = false;
override CONTACT: bool = false;
override NEAR_LIGHT: bool = false;
override CLOUD_SHADE: bool = false;
override MICRO_SHADE: bool = false;
override RELIEF: bool = false;
override FINE: bool = false;
override ROUGH_SHINE: bool = false;
override DUSTY: bool = false;
override WORN: bool = false;
override ROUND: bool = false;
override SEAMS: bool = false;
override DECALS: bool = false;
override SOFT_INSIDE: bool = false;

/// Where everything was in the frame before.
@group(0) @binding(3) var<storage, read> before_now: array<Instance>;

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

/// Whether a vertex of an imported model knows its place on the picture.
fn own_picture(part: u32) -> bool { return (part >> 30u) == 3u && (part & (1u << 28u)) == 0u; }
fn picture_at(uv: vec2<f32>, part: u32, size: vec2<f32>) -> vec2<f32> {
    // On basic shapes it repeats every so many metres, the right way up.
    if (own_picture(part)) { return uv; }
    return uv * size / skin.tile * vec2(1.0, -1.0);
}

@vertex fn vs(
    @location(5) i: u32,
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32,
) -> V {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    let bitangent = cross(normal, tangent);
    var v: V;
    v.world = o.pos.xyz + rotate(o.rot, pos * s);
    v.clip = eye.view_proj * vec4(v.world, 1.0);
    v.normal = rotate(o.rot, normalize(normal / s));
    v.tangent = rotate(o.rot, normalize(tangent * s));
    // Parts of an imported model bring their own material and colour.
    v.mat = select(o.tag.x, (part >> 24u) & 15u, part != 0u);
    v.color = select(part, o.tag.w, part == 0u || o.tag.w != 0u);
    if (PICTURES) {
        // 1: the picture is mirrored here.
        v.mat = select(0u, 1u, own_picture(part) && (part & (1u << 29u)) != 0u);
        v.color = o.tag.w;
        v.uv = picture_at(uv, part, vec2(length(tangent * s), length(bitangent * s)));
    } else {
        let tile = frame.materials[v.mat].x;
        v.uv = uv * vec2(length(tangent * s), length(bitangent * s)) / tile + o.pos.w * vec2(0.37, 0.71);
    }
    v.local = pos * s;
    v.inst = i;
    return v;
}

fn spiral(i: i32, n: i32, turn: f32) -> vec2<f32> {
    let r = sqrt((f32(i) + 0.5) / f32(n));
    let a = f32(i) * 2.39996 + turn;
    return vec2(cos(a), sin(a)) * r;
}
fn pixel_noise(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }

/// How much light of one shadow layer arrives. `size` is the radius of the lamp in metres, or the
/// tangent of the sun's radius.
fn shadow(layer: u32, world: vec3<f32>, n: vec3<f32>, l: vec3<f32>, size: f32, pixel: vec2<f32>) -> f32 {
    let info = frame.shadow_info[layer];
    let slope = 1.0 - saturate(dot(n, l));
    let flat_light = info.y == 0.0;
    var texel = info.z / frame.misc.w;
    let m = frame.shadow_proj[layer];
    if (!flat_light) { texel *= (m * vec4(world, 1.0)).w; }
    let p = m * vec4(world + n * texel * (0.9 + 2.2 * slope), 1.0);
    if (p.w <= 0.0) { return 1.0; }
    let c = p.xyz / p.w;
    let uv = c.xy * vec2(0.5, -0.5) + 0.5;
    if (any(uv < vec2(0.0)) || any(uv > vec2(1.0)) || c.z > 1.0) { return 1.0; }
    let texel_uv = 1.0 / frame.misc.w;
    var radius = 1.6 * texel_uv;
    let turn = select(0.0, pixel_noise(pixel) * 6.2832, SOFT_SHADOWS);
    if (SOFT_SHADOWS) {
        // How far away is what blocks the light? The further, the softer the edge.
        var search = size * 0.9 / info.z;
        if (flat_light) { search = min(size * 6.0 / info.z, 0.02); } else { search = min(search / p.w * 2.0, 0.05); }
        var sum = 0.0; var found = 0.0;
        for (var i = 0; i < 12; i++) {
            let at = vec2<i32>((uv + spiral(i, 12, turn) * max(search, texel_uv * 2.0)) * frame.misc.w);
            let z = textureLoad(shadow_map, at, layer, 0);
            if (z < c.z) { sum += z; found += 1.0; }
        }
        if (found == 0.0) { return 1.0; }
        let z = sum / found;
        if (flat_light) {
            radius = max(radius, min((c.z - z) * frame.shadow_info[layer].w * size / info.z, 0.02));
        } else {
            let blocker = info.x * info.y / (info.y - z * (info.y - info.x));
            radius = max(radius, min((p.w - blocker) / blocker * size / (info.z * p.w), 0.06));
        }
    }
    var sum = 0.0;
    for (var i = 0; i < SHADOW_TAPS; i++) {
        sum += textureSampleCompareLevel(shadow_map, shadow_samp, uv + spiral(i, SHADOW_TAPS, turn) * radius, layer, c.z);
    }
    return sum / f32(SHADOW_TAPS);
}

fn lamp_shadow(l: Light, world: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, pixel: vec2<f32>) -> f32 {
    var layer = u32(l.extra.y);
    if (layer == 0u) { return 1.0; }
    layer -= 1u;
    if (l.color_kind.w < 0.5) {
        // A lamp that shines all around has six maps, one for each side.
        let d = -dir; let a = abs(d);
        if (a.x >= a.y && a.x >= a.z) { layer += select(1u, 0u, d.x > 0.0); }
        else if (a.y >= a.z) { layer += select(3u, 2u, d.y > 0.0); }
        else { layer += select(5u, 4u, d.z > 0.0); }
    }
    return shadow(layer, world, n, dir, 0.09, pixel);
}

fn lamp_or_sun(sun: bool, l: Light, world: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if (sun) { return sun_shadow(world, n, pixel); }
    return lamp_shadow(l, world, n, dir, pixel);
}

fn sun_shadow(world: vec3<f32>, n: vec3<f32>, pixel: vec2<f32>) -> f32 {
    // The sharpest map that covers this place.
    for (var i = 0u; i < 3u; i++) {
        let c = (frame.shadow_proj[i] * vec4(world, 1.0)).xyz;
        if (all(abs(c.xy) < vec2(0.96)) && c.z > 0.0 && c.z < 1.0) {
            return shadow(i, world, n, frame.sun_dir.xyz, frame.sun_color.w, pixel) * under_clouds(world);
        }
    }
    return under_clouds(world);
}

/// How much sun the drifting clouds let through to a place.
fn under_clouds(world: vec3<f32>) -> f32 {
    if (!CLOUD_SHADE) { return 1.0; }
    let l = frame.sun_dir.xyz;
    let at = (world.xz + l.xz / max(l.y, 0.15) * (90.0 - world.y)) * 0.016 + eye.cam.w * vec2(0.014, 0.008);
    let n = noise2(at) * 0.58 + noise2(at * 2.3 + 9.0) * 0.28 + noise2(at * 5.1 + 4.0) * 0.14;
    return 1.0 - 0.85 * frame.finest.x * smoothstep(0.44, 0.62, n);
}

/// Small things in the way of light, looked up along a short line on the picture.
fn contact(world: vec3<f32>, n: vec3<f32>, l: vec3<f32>, dist: f32, pixel: vec2<f32>) -> f32 {
    let reach = min(0.12 + dist * 0.03, 0.7);
    let start = eye.view_proj * vec4(world + n * (0.002 + dist * 0.0012), 1.0);
    let along = eye.view_proj * vec4(l * reach, 0.0);
    let shift = fract(pixel_noise(pixel) + frame.shift.w * 0.618);
    let thick = 0.05 + reach * 0.35;
    for (var i = 0; i < 12; i++) {
        let t = (f32(i) + shift) / 12.0;
        let p = start + along * t;
        if (p.w < 0.05) { break; }
        let uv = p.xy / p.w * vec2(0.5, -0.5) + 0.5;
        if (any(uv < vec2(0.0)) || any(uv >= vec2(1.0))) { break; }
        let z = 0.05 / max(textureLoad(pre_depth, vec2<i32>(uv * frame.screen.xy), 0), 1e-7);
        let behind = p.w - z;
        if (behind > 0.001 + 0.0015 * p.w && behind < thick) { return 1.0 - frame.finer.x * (1.0 - t * t); }
    }
    return 1.0;
}

/// Light from things nearby on the picture. Half its size, so take only the samples that belong to this surface.
fn near_light(pixel: vec2<f32>, dist: f32) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(near_light_tex));
    let at = pixel * frame.screen.zw * vec2<f32>(size) - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    var sum = vec3(0.0); var weights = 0.0001;
    for (var i = 0; i < 4; i++) {
        let o = vec2(i & 1, i >> 1u);
        let s = textureLoad(near_light_tex, clamp(base + o, vec2(0), size - 1), 0);
        let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)) * (0.0005 + exp(-abs(s.w - dist) / (0.02 * dist + 0.01)));
        sum += s.rgb * w; weights += w;
    }
    return sum / weights;
}

/// How deep the gaps of the material are here, from 0 at the top to 1.
fn depth_at(uv: vec2<f32>, mat_id: u32, level: f32) -> f32 {
    if (PICTURES) { return 1.0 - textureSampleLevel(skin_fine, skin_samp, uv, level).w; }
    return 1.0 - textureSampleLevel(tex_b, samp, uv, mat_id, level).w;
}
/// Where the line of sight meets a material that has real depth.
fn sunken(v: V, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let to_cam = eye.cam.xyz - v.world;
    let dist = length(to_cam);
    let near = frame.finer.y * saturate(1.5 - dist / 16.0);
    if (near <= 0.0 || (!PICTURES && (v.mat == 9u || v.mat == 11u)) || (PICTURES && own_picture_used(v))) { return v.uv; }
    let n = normalize(v.normal);
    let t = normalize(v.tangent - n * dot(n, v.tangent) + vec3(1e-6, 0.0, 0.0));
    let view = to_cam / dist;
    let flat_view = vec2(dot(view, t), dot(view, cross(n, t)));
    let up = max(dot(view, n), 0.18);
    var tile = frame.materials[v.mat].x;
    var size = vec2<f32>(textureDimensions(tex_b));
    if (PICTURES) { tile = skin.tile; size = vec2<f32>(textureDimensions(skin_fine)); }
    // Pictures on basic shapes are the right way up, so they run down where the surface goes up.
    let way = flat_view * select(vec2(1.0), vec2(1.0, -1.0), PICTURES);
    let most = way / up * 0.075 * near / tile;
    let level = max(0.5 * log2(max(dot(dx * size, dx * size), dot(dy * size, dy * size))), 0.0);
    let steps = i32(mix(20.0, 8.0, up));
    var last = 0.0; var deep = 0.0; var below = 0.0;
    for (var i = 1; i <= steps; i++) {
        let k = f32(i) / f32(steps);
        let d = depth_at(v.uv - most * k, v.mat, level);
        if (d <= k) {
            // Between this step and the one before.
            let a = d - k; let b = below - last;
            deep = mix(k, last, a / min(a - b, -1e-4));
            return v.uv - most * deep;
        }
        last = k; below = d;
    }
    return v.uv - most;
}
fn own_picture_used(v: V) -> bool { return v.mat == 1u; }

/// The finish of a thing, packed above the kind of its edges: each part has one number for "as the material is".
struct Finish { rough: f32, metal: f32, coat: f32, sheen: f32, scatter: f32, film: f32 };
fn finish_of(tag: u32) -> Finish {
    let f = vec3(f32((tag >> 2u) & 127u), f32((tag >> 9u) & 31u), f32((tag >> 14u) & 31u));
    let g = vec3(f32((tag >> 19u) & 15u), f32((tag >> 23u) & 31u), f32((tag >> 28u) & 15u));
    return Finish((f.x - 1.0) / 126.0, (f.y - 1.0) / 30.0, f.z / 31.0, g.x / 15.0, g.y / 31.0, g.z / 15.0);
}

/// Light that has bounced off everything around, for a surface that faces `n`.
fn bounced(world: vec3<f32>, n: vec3<f32>, toward: vec3<f32>) -> vec3<f32> {
    if (frame.grid_min.w < 0.5) { return vec3(0.0); }
    let p = world + (n * 0.55 + toward * 0.15) * frame.grid_size.w;
    let cells = vec3<f32>(textureDimensions(bounce_r));
    let uvw = (saturate((p - frame.grid_min.xyz) / frame.grid_size.xyz) * (cells - 1.0) + 0.5) / cells;
    let ok = textureSampleLevel(bounce_ok, soft, uvw, 0.0).x;
    if (ok < 0.01) { return vec3(0.0); }
    let basis = vec4(1.0, n);
    let r = dot(textureSampleLevel(bounce_r, soft, uvw, 0.0), basis);
    let g = dot(textureSampleLevel(bounce_g, soft, uvw, 0.0), basis);
    let b = dot(textureSampleLevel(bounce_b, soft, uvw, 0.0), basis);
    return max(vec3(r, g, b), vec3(0.0)) / ok;
}

/// What a surface reflects of the room or the sky.
fn reflected(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>, rough: f32, view: vec3<f32>) -> vec3<f32> {
    if (frame.cube_at.w <= 0.0) { return sky(r, false); }
    var dir = r;
    if (frame.room_max.w > 0.5) {
        // The picture was taken in one place. Bend the direction so that walls appear where they are.
        let a = (frame.room_max.xyz - world) / r;
        let b = (frame.room_min.xyz - world) / r;
        let far = max(a, b);
        let t = max(min(min(far.x, far.y), far.z), 0.0);
        dir = world + r * t - frame.cube_at.xyz;
    }
    let c = textureSampleLevel(cube, soft, dir, rough * frame.cube_at.w).rgb;
    if (frame.grid_min.w < 0.5) { return c; }
    // Darker or brighter where the light around differs from where the picture was taken.
    let grey = vec3(0.2126, 0.7152, 0.0722);
    let here = dot(bounced(world, r, view), grey);
    let there = dot(bounced(frame.cube_at.xyz, r, vec3(0.0)), grey);
    return c * clamp((here + 0.004) / (there + 0.004), 0.1, 2.5);
}

/// Look for the reflection in the last picture. Returns how sure it is in w.
fn mirror(world: vec3<f32>, r: vec3<f32>, noise: f32) -> vec4<f32> {
    let reach = 14.0;
    var last = 0.0;
    var step = 0.05;
    var t = step * (0.4 + noise);
    let grow = pow(reach / step, 1.0 / f32(max(MIRROR_STEPS, 1)));
    // Steps along a line stay on a line on the screen, so one sum per step is enough.
    let start = eye.view_proj * vec4(world, 1.0);
    let along = eye.view_proj * vec4(r, 0.0);
    for (var i = 0; i < MIRROR_STEPS; i++) {
        var p = start + along * t;
        if (p.w < 0.05) { break; }
        var uv = p.xy / p.w * vec2(0.5, -0.5) + 0.5;
        if (any(uv < vec2(0.0)) || any(uv > vec2(1.0))) { break; }
        var z = 0.05 / max(textureLoad(pre_depth, vec2<i32>(uv * frame.screen.xy), 0), 1e-7);
        if (p.w > z + 0.01 * z * 0.2) {
            // Behind something: narrow it down.
            var a = last; var b = t;
            for (var k = 0; k < 5; k++) {
                let m = (a + b) * 0.5;
                p = start + along * m;
                uv = p.xy / p.w * vec2(0.5, -0.5) + 0.5;
                z = 0.05 / max(textureLoad(pre_depth, vec2<i32>(uv * frame.screen.xy), 0), 1e-7);
                if (p.w > z) { b = m; } else { a = m; }
            }
            if (abs(p.w - z) > 0.04 + 0.06 * (b - a) + 0.02 * z) { last = t; t = t * grow + 0.02; continue; }
            let old = frame.prev_view_proj * vec4(world + r * b, 1.0);
            let ouv = old.xy / old.w * vec2(0.5, -0.5) + 0.5;
            let edge = min(min(ouv.x, 1.0 - ouv.x), min(ouv.y, 1.0 - ouv.y));
            let sure = smoothstep(0.0, 0.08, edge) * (1.0 - smoothstep(reach * 0.6, reach, t));
            return vec4(min(textureSampleLevel(before, soft, ouv, 0.0).rgb, vec3(12.0)), sure);
        }
        last = t;
        t = t * grow + 0.02;
    }
    return vec4(0.0);
}

/// Steps of light instead of a smooth change, for drawn styles.
fn bands(x: f32, blur: f32) -> f32 {
    let n = frame.shading.x;
    let k = x * n;
    let w = blur * n + 0.03;
    let f = fract(k);
    return (floor(k) + smoothstep(1.0 - min(w, 0.5), 1.0, f)) / n;
}

/// Light on one part of a drawn thing: in the light, or in the shade.
/// The highlight of a real surface.
fn true_shine(n: vec3<f32>, view: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let nl = saturate(dot(n, l));
    let nv = max(abs(dot(n, view)), 0.05);
    let h = normalize(l + view);
    let nh = saturate(dot(n, h));
    let alpha = max(rough * rough, 0.02);
    let a2 = alpha * alpha;
    let den = nh * nh * (a2 - 1.0) + 1.0;
    let vis = 0.5 / mix(2.0 * nl * nv + 0.001, nl + nv, alpha);
    let f = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(view, h)), 5.0);
    return f * min(a2 / (PI * den * den) * vis, 30.0) * nl;
}
fn chance1(x: f32) -> f32 {
    let i = floor(x); let f = x - i;
    return mix(fract(sin(i * 12.9898) * 43758.5453), fract(sin((i + 1.0) * 12.9898) * 43758.5453), f * f * (3.0 - 2.0 * f));
}

/// Light around a place, for any number of directions out of one look.
struct Around { r: vec4<f32>, g: vec4<f32>, b: vec4<f32> };
fn around_at(world: vec3<f32>, toward: vec3<f32>) -> Around {
    if (frame.grid_min.w < 0.5) { return Around(vec4(0.0), vec4(0.0), vec4(0.0)); }
    let p = world + toward * 0.45 * frame.grid_size.w;
    let cells = vec3<f32>(textureDimensions(bounce_r));
    let uvw = (saturate((p - frame.grid_min.xyz) / frame.grid_size.xyz) * (cells - 1.0) + 0.5) / cells;
    let ok = textureSampleLevel(bounce_ok, soft, uvw, 0.0).x;
    if (ok < 0.01) { return Around(vec4(0.0), vec4(0.0), vec4(0.0)); }
    return Around(textureSampleLevel(bounce_r, soft, uvw, 0.0) / ok, textureSampleLevel(bounce_g, soft, uvw, 0.0) / ok, textureSampleLevel(bounce_b, soft, uvw, 0.0) / ok);
}
fn from_way(a: Around, way: vec3<f32>) -> vec3<f32> {
    let k = vec4(1.0, way);
    return max(vec3(dot(a.r, k), dot(a.g, k), dot(a.b, k)), vec3(0.0)) * frame.effects.y + frame.ambient.rgb;
}
fn grey_of(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

/// Cloth from nearby. xy: how it bends the surface, z: brightness of the threads, w: how much of it shows.
/// Diagonal twill, with thicker and thinner threads that still show when single ones no longer do.
fn woven(q: vec2<f32>, wide: f32) -> vec4<f32> {
    var out = vec4(0.0, 0.0, 1.0, 0.0);
    let slubs = saturate(1.4 - wide * 0.55);
    if (slubs > 0.0) {
        let s = noise2(vec2(q.x * 0.55, q.y * 0.035)) + noise2(vec2(q.x * 0.035 + 71.0, q.y * 0.55)) - 1.0;
        out.z += s * 0.20 * slubs;
    }
    let near = saturate(1.35 - wide * 1.7);
    if (near > 0.0) {
        let row = floor(q.y);
        let x = (q.x + row) * 0.25;
        // Three threads over, one under.
        let f = vec2(fract(x) - 0.5, q.y - row - 0.5);
        let over = smoothstep(0.5, 0.36, abs(f.x));
        let round = 1.0 - 4.0 * f.y * f.y;
        let fuzz = hash2(vec2(floor(q.x * 3.0), row)) - 0.5;
        out.x = f.x * 0.55 * near;
        out.y = f.y * 1.30 * near;
        out.z *= 1.0 + (mix(0.52, 1.10, over * (0.45 + 0.55 * round)) - 0.86 + 0.12 * fuzz) * near;
        out.w = near;
    }
    return out;
}
/// Small folds of cloth, as a slope. They give the edge between light and shade its drawn shape.
fn creases(p: vec2<f32>) -> vec2<f32> {
    let e = 0.07;
    let bent = p + 0.8 * vec2(noise2(p * 0.7 + 13.0), noise2(p * 0.7 + 47.0));
    // Longer than wide, because cloth hangs.
    let q = bent * vec2(1.5, 0.45);
    let h = noise2(q) + 0.45 * noise2(q * 2.3 + 9.0);
    let hx = noise2(q + vec2(e, 0.0)) + 0.45 * noise2((q + vec2(e, 0.0)) * 2.3 + 9.0);
    let hy = noise2(q + vec2(0.0, e)) + 0.45 * noise2((q + vec2(0.0, e)) * 2.3 + 9.0);
    return vec2(h - hx, (h - hy) * 0.4) / e;
}

/// Faces are lit as an artist would: always a little from the side, so that one large shade lies along the temple and the jaw.
fn side_light(inst: u32, l: vec3<f32>) -> vec3<f32> {
    let rot = instances[inst].rot;
    let own = rotate(vec4(-rot.xyz, rot.w), l);
    let a = atan2(own.x, own.z);
    // Away from the front, to the side the light is on already. Light from behind stays as it is.
    let b = a + 0.36 * saturate(cos(a)) * a / sqrt(a * a + 0.015);
    return rotate(rot, normalize(vec3(sin(b), own.y * 0.45, cos(b))));
}
/// The form of a face for its shade: broad sides and a front without small bumps.
fn face_form(inst: u32, n: vec3<f32>) -> vec3<f32> {
    let rot = instances[inst].rot;
    let own = rotate(vec4(-rot.xyz, rot.w), n);
    return rotate(rot, normalize(vec3(own.x * 1.35, own.y * 0.55, own.z)));
}
/// Bright light on figures ends softly below white, so that pale things keep their drawing in strong sun.
fn gentle(c: vec3<f32>) -> vec3<f32> {
    let g = max(c.r, max(c.g, c.b));
    if (g < 0.60) { return c; }
    return c * (0.60 + 0.34 * (1.0 - exp((0.60 - g) / 0.55))) / g;
}

/// Shading of figures as in a good anime game: two clean tones with a coloured, deepening shade, a warm edge on skin,
/// soft light in hair, cloth with threads and folds, metal with a clear horizon, and light from behind on every outline.
fn drawn_light(v: V, front: bool) -> vec4<f32> {
    // Known when the shader is made, so that everything else drops out of the one for leaves.
    var kind = 5u;
    if (!LEAF) { kind = u32(skin.kind); }
    var uv = v.uv;
    if (skin.faces.x > 0.5) {
        let face = u32(instances[v.inst].scale_glow.w) & 15u;
        let side = max(u32(ceil(sqrt(skin.faces.x) - 0.001)), 2u);
        uv = (saturate(uv) + vec2(f32(face % side), f32(face / side))) / f32(side);
    }
    let a = textureSampleBias(skin_color, skin_samp, uv, frame.shift.z - 0.7);
    let b = textureSampleBias(skin_fine, skin_samp, uv, frame.shift.z - 0.5);
    let extra = textureSampleBias(skin_extra, skin_samp, uv, frame.shift.z);
    if (CUTOUT) { cut(a.w, uv, dpdx(uv), dpdy(uv)); }
    var albedo = a.rgb;
    if (v.color != 0u && kind == 0u) { albedo *= unpack(v.color); }
    var ng = normalize(v.normal);
    if (!front && kind != 5u) { ng = -ng; }
    let across = normalize(v.tangent - ng * dot(ng, v.tangent) + vec3(1e-6, 0.0, 0.0));
    let along = cross(ng, across);
    let leaf = LEAF || kind == 5u;
    let soft_skin = kind == 1u || kind == 2u;
    let leather = kind == 0u && skin.shine.x > 0.0;
    let cloth = kind == 0u && !leather;
    let real = skin.faces.y;
    // People choose the colour of skin and hair. The sun gives them its light, but hardly its colour.
    let chosen = soft_skin || kind == 3u;
    let sunlight = select(frame.sun_color.rgb, mix(frame.sun_color.rgb, vec3(grey_of(frame.sun_color.rgb)), 0.85), chosen);

    var bump = (b.xy * 2.0 - 1.0) * skin.normal_strength;
    if (v.mat == 1u) { bump.y = -bump.y; }
    var weave = 0.0;
    // Threads and single hairs are finer than any picture. They fade out before they would flicker.
    let q = uv * skin.faces.z;
    let wide_q = fwidth(q);
    var big = vec2(0.0);
    if (skin.faces.w > 0.0) { big = creases(uv * skin.faces.w) * 0.20; }
    if (skin.faces.z > 0.0) {
        if (kind == 3u) {
            let near = saturate(1.3 - wide_q.x * 1.2);
            if (near > 0.0) {
                let x = q.x + 1.5 * sin(uv.y * 9.0 + q.x * 0.05);
                bump.x += (chance1(x + 0.4) - chance1(x - 0.4)) * 0.40 * near;
                albedo *= 1.0 + (chance1(x) - 0.5) * 0.20 * near;
            }
        } else if (kind == 0u) {
            let w = woven(q, max(wide_q.x, wide_q.y));
            bump += w.xy * 0.8;
            albedo *= w.z;
            weave = w.w;
        }
    }
    // Black cloth is never quite black, or no fold would show. Ink on a flat drawing is.
    if (cloth) { albedo += 0.014 * saturate(real * 5.0) * saturate(1.0 - grey_of(albedo) * 12.0); }
    // The large form makes the two tones, the fine one only the highlights: threads must not fray the edge of the shade.
    let form = normalize(ng + across * big.x + along * big.y);
    let n = normalize(form + across * bump.x + along * bump.y);
    var shaped = normalize(form + (across * bump.x + along * bump.y) * select(0.35, 1.0, leaf || kind == 3u));
    if (kind == 3u) {
        // Light falls on the whole head of hair as on one mass. Lit lock by lock it would look like metal.
        let o = instances[v.inst];
        let head = o.pos.xyz + rotate(o.rot, vec3(0.0, 0.25 * o.scale_glow.y, 0.0));
        shaped = normalize(mix(shaped, normalize(v.world - head), 0.62));
    }

    let to_cam = eye.cam.xyz - v.world;
    let dist = length(to_cam);
    let view = to_cam / dist;
    let nv = saturate(dot(n, view));
    let pixel = v.clip.xy;

    // Even light, nearly the same on all sides, so that no dirt shows between the two tones.
    let calm = normalize(mix(form * 0.45 + vec3(0.0, 0.55, 0.0) + view * 0.35, form, real * select(0.8, 0.3, kind == 2u)));
    var occl = 1.0;
    if (OCCLUSION && kind != 2u && !leaf) { occl = mix(1.0, near_occlusion(pixel, dist), max(real, 0.5) * min(frame.effects.x, 1.0)); }
    let air_light = around_at(v.world, select(view * 0.5, calm + view * 0.3, leaf));
    var around = from_way(air_light, calm) * occl;
    // Shade that belongs to the drawing, such as that of hair on a forehead.
    let painted = (b.w - 1.0) * 1.6;
    let edge = skin.shade.w;
    let blur = max(skin.shine.z, 0.004);

    var direct = vec3(0.0);
    var tone = 0.0;
    var glint = 0.0;
    var band = 0.0;
    var deep = 0.0;
    var lead = vec3(0.0, 1.0, 0.0);
    let sun = frame.sun_dir.w > 0.5;
    if (sun) {
        var l = frame.sun_dir.xyz;
        if (kind == 2u) { l = side_light(v.inst, l); }
        lead = l;
        // Small things of the figure itself give no spots of shadow, but trees and houses do.
        let off = select(select(0.08, 0.26, kind != 0u && kind != 4u), 0.7, leaf);
        let clear = smoothstep(0.25, 0.75, sun_shadow(v.world + frame.sun_dir.xyz * off, frame.sun_dir.xyz, pixel));
        let x = dot(select(shaped, face_form(v.inst, form), kind == 2u), l) + painted;
        var own = smoothstep(edge - blur, edge + blur, x);
        let light = frame.sun_color.rgb / PI;
        if (leaf) {
            let slow = saturate((x + 0.25) / 1.25);
            own = mix(own, smoothstep(edge - 0.30, edge + 0.36, x) * (0.45 + 0.55 * slow), real * 0.85);
        } else {
            // Below the drawn edge the light still swells and the shade still deepens, slowly. That gives them body.
            own *= mix(1.0, 0.80 + 0.26 * smoothstep(edge, edge + 0.9, x), select(1.0, 0.35, soft_skin));
            deep = smoothstep(edge, edge - 1.1, x);
            let y = (x - edge) / max(blur, 0.03);
            band = exp(-y * y * 0.7) * clear;
        }
        tone = own * clear;
        // How dark the shade gets is up to its colour. On skin and hair it stays light, as in a drawing.
        let least = select(select(select(0.28, 0.60, kind == 3u), 0.66, soft_skin), 0.10, leaf || kind == 4u);
        direct = light * mix(least, 1.0, tone);
        glint = clear;
        // Leaves and petals glow when the sun is behind them.
        if (leaf) {
            let through = saturate(0.35 - dot(ng, l)) * 0.35 + pow(saturate(-dot(view, l)), 3.0) * 0.8;
            direct += light * through * mix(0.35, 1.0, clear) * real;
        }
    } else if (!leaf) {
        // Without a sun, the brightest side around leads.
        let way = air_light.r.yzw * 0.25 + air_light.g.yzw * 0.6 + air_light.b.yzw * 0.15 + vec3(0.0, 0.02, 0.0) + view * 0.01;
        lead = normalize(way);
        let x = dot(shaped, lead) + painted;
        let own = smoothstep(edge - blur, edge + blur, x);
        let clean = from_way(air_light, lead) * 0.55;
        deep = smoothstep(edge, edge - 1.1, x);
        direct = clean * own;
        around *= 0.70;
        tone = own;
        band = exp(-pow((x - edge) / max(blur, 0.03), 2.0) * 0.7);
    }
    var left = lamps_near(v.world);
    while (left != 0u) {
        let i = firstTrailingBit(left);
        left &= left - 1u;
        let l = frame.lights[i];
        let d = l.pos_range.xyz - v.world;
        let dist2 = dot(d, d);
        let range2 = l.pos_range.w * l.pos_range.w;
        if (dist2 > range2) { continue; }
        let dir = d * inverseSqrt(dist2);
        let q = dist2 / range2;
        let window = saturate(1.0 - q * q);
        var power = window * window / (dist2 + 0.25);
        if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        if (power <= 0.0005) { continue; }
        let clear = smoothstep(0.25, 0.75, lamp_shadow(l, v.world + dir * min(0.2, sqrt(dist2) * 0.5), dir, dir, pixel));
        // Wider than from the sun, because lamps are near.
        let own = smoothstep(edge - 0.12, edge + 0.12, dot(shaped, dir) + painted) * clear;
        direct += l.color_kind.rgb * power / PI * mix(0.12 * clear, 1.0, own);
        if (!sun) { tone = max(tone, own * saturate(power * 4.0)); }
    }

    // Figures stay readable in dark places and calm in bright ones, as if somebody lit them for the scene.
    if (!leaf && frame.figures.x > 0.0) {
        let all = grey_of(from_way(air_light, vec3(0.0))) + grey_of(frame.sun_color.rgb) * frame.sun_dir.w / PI * 0.7 * glint;
        let lift = pow(clamp(1.35 / (all + 0.05), 0.4, 8.0), frame.figures.x);
        // Coloured light tints them only in part, so that skin stays skin and white hair stays white.
        let pure = select(min(frame.figures.x * 1.4, 0.6), min(frame.figures.x * 2.8, 0.86), chosen);
        around = mix(around, vec3(grey_of(around)), pure) * lift;
        direct = mix(direct, vec3(grey_of(direct)), pure * select(0.7, 0.95, chosen)) * lift;
    }

    let shade_color = mix(skin.shade.rgb, vec3(grey_of(skin.shade.rgb)) * vec3(1.06, 1.0, 0.98), real * select(select(0.25, 0.6, leaf), 0.10, soft_skin));
    let total = around + direct;
    var c = albedo * total * mix(shade_color * (1.0 - 0.30 * deep * select(1.0, 0.25, soft_skin || kind == 3u)), vec3(1.0), tone);
    if (!leaf) {
        // Shade is richer in colour than light, never grey.
        // The contrast of the picture makes colours stronger later on, which skin and hair have to give back beforehand.
        c = max(mix(vec3(grey_of(c)), c, select(1.0 + 0.22 * (1.0 - tone), 0.80, chosen)), vec3(0.0));
    }
    if (soft_skin) {
        // Light that has gone through skin is warm where it ends.
        c *= mix(vec3(1.0), vec3(1.05, 0.80, 0.72), band * 0.60);
    }

    if (kind == 2u) {
        // The iris: clear of any shade, brighter towards its foot, with depth that follows the eye of whoever looks.
        let iris = saturate(b.x * 2.0 - 1.0) * f32(skin.normal_strength == 0.0);
        if (iris > 0.0) {
            let foot = 1.0 - b.y;
            let lit = albedo * (total * 0.45 + grey_of(total) * 0.55);
            let shine = smoothstep(0.35, 1.0, foot);
            let rich = max(mix(vec3(grey_of(lit)), lit, 1.25), vec3(0.0));
            c = mix(c, rich * mix(0.72, 1.35, shine) + albedo * albedo * shine * 0.35, iris);
        }
    } else if (kind == 3u) {
        // Hair is a mass that light sinks into: darker below and inside, and lit through where it ends.
        let under = smoothstep(0.35, -0.75, shaped.y);
        c *= 1.0 - 0.10 * under;
        let above = normalize(vec3(0.0, 0.9, 0.0) + lead * 0.45 + view * 0.35);
        let h = normalize(above + view);
        let jitter = b.z - 0.5;
        let t1 = normalize(along + n * (skin.shine.y + jitter * 0.30));
        let t2 = normalize(along + n * (skin.shine.y + 0.14 + jitter * 0.45));
        let s1 = sqrt(max(1.0 - dot(t1, h) * dot(t1, h), 0.0));
        let s2 = sqrt(max(1.0 - dot(t2, h) * dot(t2, h), 0.0));
        let ring = smoothstep(0.20, 0.95, pow(s1, 90.0) * (0.60 + 0.8 * b.z));
        let wide = pow(s2, 26.0) * (0.5 + b.z);
        let facing = smoothstep(0.05, 0.55, nv);
        c += total * facing * skin.shine.x * mix(0.30, 1.0, tone) * (mix(albedo, vec3(1.0), 0.6) * ring * 0.60 + albedo * wide * 0.42);
        if (sun) {
            let through = pow(saturate(-dot(view, frame.sun_dir.xyz)), 3.0) * (1.0 - nv) * glint;
            c += albedo * sunlight / PI * through * 0.8;
        }
    } else if (kind == 4u) {
        // Metal as a painter sees it: a dark heart, a bright sky with a sharp horizon, and one streak of light.
        let r = reflect(-view, n);
        let rough = clamp(b.z, 0.05, 0.9);
        let h = r.y + 0.10 * sin(r.x * 5.0 + r.z * 3.0);
        let crisp = 0.02 + rough * 0.45;
        let sky_side = smoothstep(-crisp, crisp, h - 0.05);
        let streak = smoothstep(0.24 + crisp, 0.24, abs(h - 0.42)) * smoothstep(1.0, 0.3, rough);
        let ground = smoothstep(-0.15, -0.85, h);
        let mirror = reflected(v.world, n, r, rough, view);
        // Even black metal shows the place around it.
        let plate = max(albedo, vec3(0.055)) + 0.35 * pow(1.0 - nv, 4.0);
        let drawn = total * (0.20 + 0.60 * sky_side + 0.55 * streak * mix(0.5, 1.0, tone) + 0.22 * ground);
        c = plate * mix(drawn, drawn * 0.55 + mirror * 1.1, real) * mix(0.62, 1.0, max(tone, sky_side * 0.5));
        var spark = vec3(0.0);
        if (sun) { spark = true_shine(n, view, frame.sun_dir.xyz, clamp(rough, 0.12, 0.9), mix(albedo, vec3(1.0), 0.10)) * frame.sun_color.rgb * glint; }
        c += min(spark, vec3(0.9)) * (0.25 + 0.7 * skin.shine.x);
        // Nothing is so polished that it shows only its surroundings: each plate has a tone of its own, by the way it faces.
        let faced = saturate(dot(shaped, normalize(lead + view * 0.5)) * 0.6 + 0.4);
        c += (albedo * 0.5 + 0.060) * total * faced * faced;
        // Worn edges catch the light, so that dark plates and thorns stand apart from each other.
        let turn = length(fwidth(ng)) / max(length(fwidth(v.world)), 1e-5);
        let worn = smoothstep(18.0, 90.0, turn) * 0.5 + smoothstep(0.45, 0.85, 1.0 - nv);
        c += (albedo + 0.10) * total * worn * 0.42;
    } else if (!leaf) {
        let dn = fwidth(n);
        var rough = clamp(select(b.z, 0.46, soft_skin), 0.08, 0.95);
        rough = sqrt(rough * rough + min(dot(dn, dn) * 0.35, 0.15));
        let f0 = vec3(select(0.04, 0.028, soft_skin));
        if (leather || soft_skin) {
            var shine = vec3(0.0);
            if (sun) { shine = true_shine(n, view, frame.sun_dir.xyz, rough, f0) * sunlight * glint; }
            let r = reflect(-view, n);
            let k = pow(1.0 - nv, 4.0) * (1.0 - rough) + f0.x;
            shine += from_way(air_light, r) * k * occl;
            c += shine * select(0.35, 1.0, leather) * max(real, 0.3);
        }
        if (leather) {
            // A broad, soft light that shows the bend of the leather, and a smaller one on top.
            let h = normalize(lead + view + vec3(0.0, 0.25, 0.0));
            let s = saturate(dot(n, h));
            c += total * mix(albedo, vec3(0.55), 0.30) * (pow(s, 7.0) * 0.32 + pow(s, mix(110.0, 26.0, b.z)) * 0.55) * skin.shine.x * mix(0.30, 1.0, tone);
        }
        if (cloth) {
            // A broad, soft light over every fold, so that dark cloth has a shape too.
            let up = normalize(lead + view * 0.6 + vec3(0.0, 0.3, 0.0));
            c += total * (albedo * 0.7 + 0.052) * pow(saturate(dot(shaped, up)), 3.0) * mix(0.30, 1.0, tone);
            // The fine fuzz of cloth catches light at its edges, and threads shine along their length.
            let fuzz = pow(1.0 - nv, 3.0);
            c += total * (albedo * 0.9 + 0.012) * fuzz * 0.55;
            let h = normalize(lead + view);
            let t = dot(normalize(across + along + n * bump.y), h);
            c += total * (albedo * 0.8 + 0.01) * pow(max(1.0 - t * t, 0.0), 12.0) * saturate(dot(shaped, h)) * mix(0.10, 0.22, weave) * mix(0.35, 1.0, tone);
        }
    }

    // Polished metal may shine more than cloth, but a plate must not turn white as a whole either.
    if (!leaf && frame.figures.x > 0.0) { c = select(gentle(c), gentle(c * 0.72) / 0.72, kind == 4u); }
    if (skin.shine.w > 0.0) {
        // The outline takes the light that comes from behind the figure. It binds it to the place it stands in.
        let rim = smoothstep(0.52, 0.80, 1.0 - saturate(dot(shaped, view))) * skin.shine.w * select(1.0, 0.5, soft_skin);
        let toward = saturate(dot(shaped, frame.sun_dir.xyz) * 0.6 + 0.55) * f32(sun);
        let behind = from_way(air_light, normalize(-view + shaped * 0.6));
        c += rim * (albedo * 0.75 + select(0.06, 0.20, kind == 4u)) * (sunlight / PI * toward * glint * 0.8 + select(behind, vec3(grey_of(behind)), chosen) * 1.3) * occl;
    }
    c += extra.rgb * skin.glow;
    return vec4(min(air(c, v.world, view, dist, pixel), vec3(5000.0)), 1.0);
}

// Ink lines: the backs of a copy that is a little larger, in a dark tone of the thing's own colour.
struct Ink { @invariant @builtin(position) clip: vec4<f32>, @location(0) world: vec3<f32>, @location(1) uv: vec2<f32> };
@vertex fn vs_ink(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32) -> Ink {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    var k: Ink;
    k.world = o.pos.xyz + rotate(o.rot, pos * s);
    k.uv = picture_at(uv, part, vec2(length(tangent * s), length(cross(normal, tangent) * s)));
    var clip = eye.view_proj * vec4(k.world, 1.0);
    // Shapes with hard edges bring a direction that all faces of a corner share.
    var out_of = normal;
    if (SLIPS && skin.normal_strength < 0.0) { out_of = tangent; }
    let n = rotate(o.rot, normalize(out_of / s));
    let on_screen = (eye.view_proj * vec4(n, 0.0)).xy * frame.screen.xy;
    let way = on_screen / max(length(on_screen), 1e-5);
    let unit = frame.screen.y / 1080.0;
    let near = max(clip.w, 0.05);
    // As wide as it is on the thing, but never so thin that it breaks, nor thick in a close look.
    var wide = clamp(skin.line.w * frame.screen.y / (2.0 * frame.up.w * near), 0.5 * unit * saturate(14.0 / near), 2.6 * unit);
    if (skin.kind == 3.0) { wide *= 1.0 - 0.75 * smoothstep(0.55, 1.0, k.uv.y); }
    clip = vec4(clip.xy + way * wide * 2.0 * frame.screen.zw * clip.w, clip.z * select(0.9993, 0.997, skin.kind == 2.0), clip.w);
    if (SLIPS && skin.kind == 6.0) {
        // A line of pure colour that slipped to one side. Its width swells along the way, as if a pen had drawn it.
        let p = pos * s;
        let press = 0.75 + 0.45 * sin(p.z * 61.0 + p.y * 83.0 + sign(skin.faces.x));
        clip = vec4(clip.x + skin.faces.x * press * unit * 2.0 * frame.screen.z * clip.w, clip.y, clip.z * 0.985, clip.w);
    }
    k.clip = clip;
    return k;
}
@fragment fn fs_ink(k: Ink) -> @location(0) vec4<f32> {
    if (CUTOUT) { cut(textureSample(skin_color, skin_samp, k.uv).w, k.uv, dpdx(k.uv), dpdy(k.uv)); }
    let to_cam = eye.cam.xyz - k.world;
    let dist = length(to_cam);
    let view = to_cam / dist;
    let light = bounced(k.world, view, view) * frame.effects.y + frame.ambient.rgb + frame.sun_color.rgb * frame.sun_dir.w * 0.16;
    if (SLIPS && skin.kind == 6.0) { return vec4(skin.line.rgb * max(grey_of(light), 0.25) * 1.6, 1.0); }
    return vec4(air(skin.line.rgb * light, k.world, view, dist, k.clip.xy), 1.0);
}

/// Drawn as in an anime, whatever the style. An entry of its own, because this much code slows down `fs` even when it is skipped.
@fragment fn fs_toon(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return drawn_light(v, front); }

@fragment fn fs(seen_at: V, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var v = seen_at;
    //@surface: land has its own code in `ground.wgsl` from here on.
    if (RELIEF && !CAPTURE && !CUTOUT) { v.uv = sunken(v, dpdx(v.uv), dpdy(v.uv)); }
    let o = instances[v.inst];
    let mat_id = v.mat;
    var mat = frame.materials[mat_id];
    var a: vec4<f32>; var b: vec4<f32>;
    let detail = frame.shading.y;
    var shine = vec3(0.0);
    if (PICTURES) {
        a = textureSampleBias(skin_color, skin_samp, v.uv, frame.shift.z);
        b = textureSampleBias(skin_fine, skin_samp, v.uv, frame.shift.z);
        let extra = textureSampleBias(skin_extra, skin_samp, v.uv, frame.shift.z);
        if (CUTOUT) { cut(a.w, v.uv, dpdx(v.uv), dpdy(v.uv)); }
        a.w = 0.0;
        mat = vec4(skin.tile, extra.w, 0.0, skin.normal_strength);
        shine = extra.rgb * skin.glow;
        if (detail < 0.999) {
            a = vec4(mix(textureSampleLevel(skin_color, skin_samp, v.uv, 5.0).rgb, a.rgb, detail), 0.0);
            b = mix(vec4(0.5, 0.5, 0.6, 1.0), b, detail);
        }
    } else {
        a = textureSampleBias(tex_a, samp, v.uv, mat_id, frame.shift.z);
        b = textureSampleBias(tex_b, samp, v.uv, mat_id, frame.shift.z);
    }
    if (!PICTURES && detail < 0.999) {
        var plain = textureSampleLevel(tex_a, samp, v.uv, mat_id, 12.0).rgb;
        var calm = vec4(0.5, 0.5, 0.6, 1.0);
        let pattern = frame.ambient.w;
        if (pattern > 0.0) {
            // The large shapes of the material as somebody would draw them: clear joints, and a few clean tones.
            let form = textureSampleBias(tex_b, samp, v.uv, mat_id, frame.shift.z + 1.0);
            let tone = dot(textureSampleBias(tex_a, samp, v.uv, mat_id, frame.shift.z + 2.5).rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[mat_id].x;
            let k = clamp(tone, 0.3, 1.7) * 3.5;
            let steps = (floor(k) + smoothstep(0.35, 0.65, fract(k))) / 3.5;
            let joint = smoothstep(0.42, 0.62, form.w);
            plain *= mix(1.0, mix(0.45, 1.0, joint) * (0.55 + 0.45 * steps), pattern);
            calm = vec4(mix(vec2(0.5), form.xy, 0.4 * pattern), 0.6, mix(1.0, joint, 0.5 * pattern));
        }
        a = vec4(mix(plain, a.rgb, detail), a.w);
        b = mix(calm, b, detail);
    }

    var ng = normalize(v.normal);
    if (CUTOUT && !front) { ng = -ng; }
    if (frame.shading.z > 0.5 && !CAPTURE) {
        let facet = normalize(cross(dpdy(v.world), dpdx(v.world)));
        ng = select(-facet, facet, dot(facet, ng) > 0.0);
    }
    var t = v.tangent - ng * dot(ng, v.tangent);
    // On round things the picture can run straight out of the surface. Any direction along it will do then.
    if (dot(t, t) < 1e-6) { t = cross(ng, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(ng.x) > 0.7)); }
    t = normalize(t);
    var nt = (b.xy * 2.0 - 1.0) * mat.w * frame.finest.w;
    if (PICTURES && mat_id == 1u) { nt.y = -nt.y; }
    var n = normalize(ng + t * nt.x + cross(ng, t) * nt.y);

    var albedo = a.rgb;
    if (v.color != 0u) {
        if (PICTURES) {
            albedo *= unpack(v.color);
        } else {
            // Painted things show less of the pattern below than bare ones.
            let bright = dot(a.rgb, vec3(0.2126, 0.7152, 0.0722)) * frame.detail[mat_id].x;
            albedo = unpack(v.color) * mix(1.0, clamp(bright, 0.3, 1.5), 0.45);
        }
    }
    // Where single blades of grass can't be made out any more, the ground takes on their colour.
    if (GRASS_GROWS && !PICTURES && mat_id == 15u) {
        if (frame.fire.w > 0.0) {
            // Trodden earth: paler, redder and with small stones in it.
            let bare = 1.0 - grass_cover(v.world.xz);
            let grit = noise2(v.world.xz * 23.0) * 0.6 + noise2(v.world.xz * 61.0) * 0.4;
            let grey = dot(albedo, vec3(0.3, 0.6, 0.1));
            albedo = mix(albedo, mix(vec3(grey), albedo, 0.52) * vec3(1.08, 0.92, 0.88) * (0.72 + 0.55 * grit), bare * 0.9);
        }
        albedo = mix(albedo, frame.figures.yzw * (0.55 + 0.45 * b.w), 0.45 * smoothstep(8.0, 46.0, distance(eye.cam.xyz, v.world)));
    }
    //@surface end
    let leaf = !PICTURES && (v.color >> 28u) == 9u;
    // Nothing outside a workshop is the same all over: broad stains, streaks down walls, dirt near the ground, moss on top.
    let age = frame.room_min.w;
    if (age > 0.0 && mat_id != 11u && mat_id != 9u) {
        let w = v.world;
        let small = noise2(w.xz * 1.7 - w.y * 1.3);
        let wide = noise2(w.xz * 0.45 + w.y * 0.37);
        let broad = wide * 0.6 + small * 0.4;
        let soft_k = age * (0.35 + 0.65 * detail) * (1.0 - 0.6 * mat.y);
        albedo *= 1.0 + (broad - 0.5) * 0.55 * soft_k;
        albedo *= mix(vec3(1.0), mix(vec3(0.95, 0.99, 1.06), vec3(1.06, 1.0, 0.92), smoothstep(0.15, 0.85, 1.0 - wide)), soft_k);
        let up = abs(ng.y);
        if (up < 0.5) {
            let along = dot(w, vec3(ng.z, 0.0, -ng.x));
            let run = smoothstep(0.55, 0.95, noise2(vec2(along * 6.0, w.y * 0.4)) * 0.75 + small * 0.25 + 0.12);
            let foot = v.local.y + o.scale_glow.y * 0.5;
            let dirt = smoothstep(1.1, 0.0, foot + broad * 0.7 - 0.35) * smoothstep(0.6, 2.0, o.scale_glow.y);
            albedo *= 1.0 - soft_k * (run * 0.28 + dirt * 0.42);
        } else if (ng.y > 0.5 && frame.sky_top.w > 0.5 && mat.y < 0.5 && mat_id != 15u && !PICTURES) {
            let moss = smoothstep(0.62, 0.85, noise2(w.xz * 0.33 + 40.0) * 0.75 + small * 0.2 + (1.0 - b.w) * 0.22);
            albedo = mix(albedo, vec3(0.055, 0.082, 0.022) * (0.6 + broad), moss * soft_k * 0.55);
        }
    }
    // A lamp: material 11 shines in its own colour.
    if (!PICTURES && mat_id == 11u) { shine = albedo * o.scale_glow.w * 6.0; }
    var rough = b.z;
    var cavity = b.w;
    var metal = mat.y;

    var coat = 0.0; var sheen = 0.0; var scatter = 0.0; var film = 0.0;
    if (FINISH && o.tag.y > 3u) {
        let f = finish_of(o.tag.y);
        if (f.rough >= 0.0) {
            // The pattern of the material stays visible in how it shines, around the new value.
            var usual = textureSampleLevel(tex_b, samp, v.uv, mat_id, 12.0).z;
            if (PICTURES) { usual = textureSampleLevel(skin_fine, skin_samp, v.uv, 12.0).z; }
            rough = clamp(f.rough + (rough - usual) * min(f.rough * 3.0, 1.0), 0.0, 1.0);
        }
        if (f.metal >= 0.0) { metal = f.metal; }
        coat = f.coat; sheen = f.sheen; scatter = f.scatter; film = f.film;
    }
    if (FINE && !CAPTURE && mat_id != 9u) {
        // Grain too fine for any picture. It fades before it could flicker.
        let w = v.world;
        let dots = length(fwidth(w));
        let p = w.xz + w.y * vec2(0.73, 0.41) + vec2(w.x, w.z) * ng.y * 0.37;
        let near = frame.finer.z * saturate(1.4 - dots * 420.0);
        let broad = frame.finer.z * saturate(1.4 - dots * 130.0);
        if (broad > 0.0) {
            var g = vec2(noise2(p * 91.0) - 0.5, noise2(p * 91.0 + 37.0) - 0.5) * 0.26 * broad;
            if (near > 0.0) { g += vec2(noise2(p * 310.0 + 5.0) - 0.5, noise2(p * 310.0 + 71.0) - 0.5) * 0.30 * near; }
            g *= 1.0 - 0.6 * metal;
            n = normalize(n + t_of(ng) * g.x + cross(ng, t_of(ng)) * g.y);
            albedo *= 1.0 + (g.x + g.y) * 0.5;
            rough = clamp(rough + (g.x - g.y) * 0.25, 0.03, 1.0);
        }
    }

    if (SOFT_INSIDE && !CAPTURE && mat_id != 11u) { scatter = max(scatter, frame.marks.w * softness(mat_id) * (1.0 - metal)); }
    // What lies on a surface or was cut into it. Figures go without, because it would swim on their skin.
    if ((DUSTY || SEAMS || DECALS) && !CAPTURE && !CUTOUT && !leaf && mat_id != 11u && (o.tag.z & 256u) == 0u) {
        let on = on_surface(v, o, ng);
        var s = Skinned(albedo, rough, metal, cavity, n);
        if (SEAMS) { seams(&s, on, mat_id); }
        if (DECALS && mat_id != 15u && on.size > 1.1 && on.even > 0.0) { decals(&s, on, v.world, ng); }
        if (DUSTY) { scuffs(&s, on, ng); }
        albedo = s.albedo; rough = s.rough; metal = s.metal; cavity = s.cavity; n = s.n;
    }

    // Raised edges are worn bright and catch the light, as on real things.
    let half = o.scale_glow.xyz * 0.5;
    let edges = o.tag.y & 3u;
    if (edges != 0u && !CAPTURE) {
        var e: f32;
        var toward: vec3<f32>;
        if (edges == 1u) {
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
        var bevel = min(0.014, size * 0.25);
        if (ROUND) { bevel = min(0.014 + 0.022 * frame.marks.z, size * 0.3); }
        var strong = mat.z;
        if (WORN) { strong = min(mat.z + frame.worn.y * 1.2, 1.6); bevel = max(bevel, min(0.014 + 0.016 * frame.worn.y, size * 0.3)); }
        let pixel = fwidth(e);
        let round_off = (1.0 - smoothstep(0.0, bevel + pixel, e)) * bevel / (bevel + pixel);
        n = normalize(n + rotate(o.rot, toward) * round_off * 0.9);
        let wear = (1.0 - smoothstep(bevel * 0.2, bevel * (0.7 + 1.6 * cavity), e + (a.g - 0.1) * bevel)) * strong * detail * bevel / (bevel + pixel * 0.5);
        albedo = mix(albedo, max(albedo * 2.6, vec3(0.30, 0.285, 0.265) * mix(0.55, 1.6, metal)), wear * 0.75);
        rough = mix(rough, max(rough * 0.8, 0.27), wear);
        cavity = mix(cavity, 1.0, wear);
    }

    if ((WORN || ROUND) && edges == 0u && !CAPTURE && !CUTOUT && !leaf && mat_id != 11u && (o.tag.z & 256u) == 0u) {
        // Nobody has said where the edges of this are, so they are looked up in the picture.
        let e = fall(v.world, 0.016 + 0.02 * max(frame.worn.y, frame.marks.z), v.clip.xy);
        if (ROUND) { n = normalize(n + e.xyz * 0.8 * frame.marks.z); }
        if (WORN) {
            let w = v.world * 9.0;
            let chips = noise2(w.xz + w.y * 0.7) * 0.55 + noise2(w.xy * 3.1 + w.z * 2.3) * 0.45;
            let wear = smoothstep(0.62, 0.30, chips - e.w * 0.35) * smoothstep(0.1, 0.7, e.w) * min(frame.worn.y, 1.0) * max(detail, 0.3);
            albedo = mix(albedo, max(albedo * 1.9, vec3(0.30, 0.285, 0.265) * mix(0.75, 1.6, metal)), wear * 0.75);
            rough = mix(rough, max(rough * 0.8, 0.27), wear);
            cavity = mix(cavity, 1.0, wear);
        }
    }

    // Models know which of their triangles are narrow outer edges.
    if (!PICTURES && !CAPTURE && (v.color >> 29u) == 5u && mat_id != 11u) {
        let w = v.world * 9.0;
        let chips = noise2(w.xz + w.y * 0.7) * 0.6 + noise2(w.xy * 3.1 + w.z * 2.3) * 0.4;
        let wear = smoothstep(0.30, 0.55, chips) * max(mat.z, 0.75) * detail;
        albedo = mix(albedo, max(albedo * 1.7, vec3(0.30, 0.285, 0.265) * mix(0.8, 1.5, metal)), wear * 0.7);
        rough = mix(rough, 0.32, wear * 0.8);
        cavity = mix(cavity, 1.0, wear);
    }

    // Water darkens what it soaks into, and stands in puddles on level ground.
    // Below growing grass the ground is out of sight and doesn't glare.
    let wet = select(frame.weather.x, 0.0, GRASS_GROWS && !PICTURES && mat_id == 15u);
    if (wet > 0.0) {
        let level = smoothstep(0.75, 0.98, ng.y);
        let deep = cloud_noise(v.world.xz * 0.55);
        let pool = smoothstep(0.62 - 0.35 * wet, 0.72 - 0.35 * wet, deep) * level;
        // When the sun is out and it isn't raining, only the surroundings of a puddle are still damp.
        let dry = saturate(frame.sun_dir.w - frame.weather.y * 20.0);
        let damp = wet * mix(1.0, 0.12 + 0.88 * smoothstep(0.50 - 0.35 * wet, 0.64 - 0.35 * wet, deep) * level, dry);
        albedo *= mix(1.0, 0.55, damp * (1.0 - metal));
        rough = mix(rough, min(rough, 0.24), damp * (0.55 + 0.45 * level));
        rough = mix(rough, 0.05, pool * max(wet, dry * 0.9));
        n = normalize(mix(n, mix(ng, vec3(0.0, 1.0, 0.0), dry * 0.8), pool * max(wet, dry * 0.9) * 0.96));
        cavity = mix(cavity, 1.0, pool);
        // In a drawn world puddles mirror the sky more clearly than real ones, as a painter would show them.
        if (GRASS_GROWS) {
            let clear = pool * dry * 0.55;
            albedo = mix(albedo, vec3(0.62), clear);
            metal = max(metal, clear);
        }
        if (pool > 0.0 && frame.weather.y > 0.0 && !CAPTURE) {
            // Rings from raindrops.
            let cell = v.world.xz * 5.0;
            let id = floor(cell);
            let when = fract(eye.cam.w * 1.4 + hash2(id));
            let d = fract(cell) - 0.5 - (vec2(hash2(id + 31.0), hash2(id + 77.0)) - 0.5) * 0.4;
            let ring = sin((length(d) - when * 0.45) * 60.0) * smoothstep(0.08, 0.0, abs(length(d) - when * 0.45)) * (1.0 - when);
            n = normalize(n + vec3(d.x, 0.0, d.y) * ring * 0.7 * frame.weather.y);
        }
    }
    if (frame.weather.z > 0.0) {
        let lies = smoothstep(0.55, 0.8, n.y + (cavity - 0.5) * 0.2 + cloud_noise(v.world.xz * 2.0) * 0.3 - 0.15) * min(frame.weather.z * 1.5, 1.0);
        albedo = mix(albedo, vec3(0.82, 0.86, 0.92), lies);
        rough = mix(rough, 0.75, lies);
        metal *= 1.0 - lies;
        n = normalize(mix(n, ng, lies * 0.7));
    }

    // Metal shows only what it mirrors. In styles without reflections it gets a plain colour, or it would be black.
    metal *= saturate(frame.effects.z * 2.5);

    // Keep tiny highlights from sparkling far away.
    let dn = fwidth(n);
    rough = clamp(sqrt(rough * rough + min(dot(dn, dn) * 0.35, 0.18)), 0.05, 0.95);

    let to_cam = eye.cam.xyz - v.world;
    let dist = length(to_cam);
    let view = to_cam / dist;
    let nv = max(abs(dot(n, view)), 0.02);
    var f0 = mix(vec3(0.04), albedo, metal);
    if (FINISH && film > 0.0) {
        // Light mirrored at both sides of a thin film adds up differently for each colour and angle.
        f0 = mix(f0, 0.5 + 0.5 * cos(6.2832 * (nv * 1.15 + vec3(0.0, 0.33, 0.67))), film * 0.75);
    }
    let diffuse = albedo * (1.0 - metal) / PI;
    let alpha = max(rough * rough, 0.012);
    let a2 = alpha * alpha;
    let drawn = frame.shading.x > 0.5 && !CAPTURE;
    let pixel = v.clip.xy;

    var c = vec3(0.0);
    // Shines on top of the material: lacquer, and the soft fibres of velvet.
    var gloss = vec3(0.0);
    let fibre = mix(vec3(1.0), albedo / max(max(albedo.r, max(albedo.g, albedo.b)), 0.001), 0.6);
    var richer = vec3(1.0);
    if (ROUGH_SHINE) {
        let k = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
        let x = min(k.x * k.x, exp2(-9.28 * nv)) * k.x + k.y;
        richer = 1.0 + f0 * (1.0 / clamp(k.z + k.w, 0.3, 1.0) - 1.0);
    }
    let count = u32(frame.misc.y);
    var left = lamps_near(v.world);
    var more = frame.sun_dir.w > 0.5;
    loop {
        // The lamps that reach this place, then the sun.
        var i = count;
        if (left != 0u) { i = firstTrailingBit(left); left &= left - 1u; }
        else if (more) { more = false; }
        else { break; }
        var dir: vec3<f32>; var color: vec3<f32>; var power = 1.0;
        var l: Light;
        if (i == count) {
            dir = frame.sun_dir.xyz;
            color = frame.sun_color.rgb;
        } else {
            l = frame.lights[i];
            let d = l.pos_range.xyz - v.world;
            let dist2 = dot(d, d);
            let range2 = l.pos_range.w * l.pos_range.w;
            if (dist2 > range2) { continue; }
            dir = d * inverseSqrt(dist2);
            color = l.color_kind.rgb;
            let q = dist2 / range2;
            let window = saturate(1.0 - q * q);
            power = window * window / (dist2 + 0.05);
            if (l.color_kind.w > 0.5) { power *= smoothstep(l.dir_cos.w, l.extra.x, dot(-dir, l.dir_cos.xyz)); }
        }
        var nl = dot(n, dir);
        // Leaves let light through, and glow when the sun is behind them.
        if (leaf) { nl = max((nl + 0.45) / 1.45, 0.0) * 0.85 + 0.55 * pow(saturate(-dot(view, dir)), 3.0); }
        let straight = nl;
        // Wax, skin and jade let light in, so it reaches a little around the corner.
        if ((FINISH || SOFT_INSIDE) && scatter > 0.0) { nl = (nl + 0.6 * scatter) / (1.0 + 0.6 * scatter); }
        if (nl <= 0.0 || power <= 0.0) { continue; }
        var lit = nl;
        var place = v.world;
        if ((FINISH || SOFT_INSIDE) && scatter > 0.0) { place += dir * scatter * 0.14; }
        var shade: f32;
        if (RAYS) {
            shade = 1.0;
            // Light too weak to see is not worth a ray, and leaves shade each other well enough without.
            let strength = nl * power * max(color.r, max(color.g, color.b));
            if (CUTOUT || strength < 0.004) { shade = lamp_or_sun(i == count, l, place, ng, dir, pixel); }
            else if (i == count) { shade = traced_shadow(place, ng, dir, 10000.0, frame.sun_color.w, pixel) * under_clouds(v.world); }
            else if (l.extra.z > 0.0) { shade = traced_shadow(v.world, ng, dir, max(distance(l.pos_range.xyz, v.world) - l.extra.z / select(0.58, max(dot(-dir, l.dir_cos.xyz), 0.1), l.color_kind.w > 0.5), 0.0), 0.09, pixel); }
        }
        else if (i == count) { shade = sun_shadow(place, ng, pixel); } else { shade = lamp_shadow(l, place, ng, dir, pixel); }
        if (MICRO_SHADE) { shade *= mix(1.0, saturate(straight + 2.0 * cavity * cavity - 1.0), frame.finest.y); }
        if (CONTACT && !CAPTURE && !leaf && shade > 0.02 && (i == count || l.extra.z > 0.0) && nl * power * max(color.r, max(color.g, color.b)) > 0.01) {
            shade *= contact(v.world, ng, dir, dist, pixel);
        }
        if (drawn) {
            lit = bands(saturate(nl * smoothstep(0.35, 0.65, shade)), length(dn));
        } else {
            lit *= shade;
        }
        if (lit <= 0.0) { continue; }
        if (CAPTURE) {
            c += albedo * (1.0 - metal * 0.4) / PI * color * power * lit;
            continue;
        }
        let h = normalize(dir + view);
        let nh = saturate(dot(n, h));
        let vh = saturate(dot(view, h));
        let den = nh * nh * (a2 - 1.0) + 1.0;
        let ndf = a2 / (PI * den * den);
        let vis = 0.5 / mix(2.0 * nl * nv, nl + nv, alpha);
        let fres = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
        var spark = min(ndf * vis, 40.0);
        if (drawn) { spark = smoothstep(0.45, 0.55, pow(nh, 2.0 / a2 * 0.25 + 2.0)) * (1.0 - rough) * 1.2; }
        var soaked = diffuse;
        if ((FINISH || SOFT_INSIDE) && scatter > 0.0) {
            // Where little light arrives, it has come through the material and taken on its colour.
            soaked *= mix(vec3(1.0), fibre * vec3(1.25, 0.85, 0.75), scatter * (1.0 - smoothstep(0.0, 0.7, nl)));
        }
        c += (soaked * (1.0 - fres) + fres * spark * richer * frame.effects.z) * color * power * lit;
        if (FINISH && coat + sheen > 0.0) {
            let bare = saturate(dot(ng, h));
            let d = bare * bare * (0.0009 - 1.0) + 1.0;
            let over = (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * min(0.0009 / (PI * d * d) * 0.25 / max(vh * vh, 0.1), 60.0);
            let hair = pow(max(1.0 - nh * nh, 0.0), 1.6) * 0.45 / (4.0 * (nl + nv - nl * nv));
            gloss += (coat * over + sheen * hair * fibre) * color * power * lit;
        }
    }

    // Light from all around.
    var occl = mix(0.35, 1.0, cavity);
    if (OCCLUSION && !CAPTURE) {
        occl *= near_occlusion(pixel, dist);
    } else if (frame.room_max.w > 0.5) {
        let to_wall = min(v.world - frame.room_min.xyz, frame.room_max.xyz - v.world) + abs(ng) * 2.0;
        occl *= saturate(0.42 + 0.58 * smoothstep(0.0, 1.1, min(min(to_wall.x, to_wall.y), to_wall.z)));
    }
    occl = mix(1.0, occl, min(frame.effects.x, 1.0));
    if (frame.effects.x > 1.0) { occl = pow(occl, frame.effects.x); }
    // More than is real may be seen, but must not be passed on, or it would grow without end.
    let around = bounced(v.world, n, view) * select(frame.effects.y, min(frame.effects.y, 1.0) * 0.9, CAPTURE) + frame.ambient.rgb * (0.6 + 0.4 * n.y);
    // Light corners of coloured things pass more light on.
    let open = max(vec3(occl), ((occl * (2.0404 * albedo - 0.3324) - (4.7951 * albedo - 0.6417)) * occl + (2.7552 * albedo + 0.6903)) * occl);
    c += around * albedo * (1.0 - metal) * open;
    if (NEAR_LIGHT && !CAPTURE) { c += near_light(pixel, dist) * frame.finer.w * albedo * (1.0 - metal) * mix(1.0, cavity, 0.5); }
    if (CAPTURE) {
        c += around * albedo * metal * 0.6;
    } else if (frame.effects.z > 0.0) {
        let r = reflect(-view, n);
        var seen = reflected(v.world, n, r, rough, view);
        // Karis' fit of how much is reflected at each angle.
        let k = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
        let x = min(k.x * k.x, exp2(-9.28 * nv)) * k.x + k.y;
        let f = f0 * (-1.04 * x + k.z) + (1.04 * x + k.w);
        // Worth the search only where it would show.
        let clear = 1.0 - smoothstep(0.22, 0.42, rough);
        if (RAYS && !drawn) {
            if (clear * max(f.x, max(f.y, f.z)) > 0.02) { seen = mix(seen, traced_mirror(v.world, ng, r, rough, pixel), clear); }
        } else if (MIRROR_STEPS > 0 && !drawn && clear * max(f.x, max(f.y, f.z)) > 0.02) {
            let m = mirror(v.world + ng * 0.01, r, pixel_noise(pixel));
            seen = mix(seen, m.rgb, m.w * clear);
        }
        let hidden = saturate(pow(nv + occl, exp2(-16.0 * rough - 1.0)) - 1.0 + occl);
        c += seen * f * richer * hidden * frame.effects.z;
        if (FINISH && coat > 0.0) {
            let once = coat * (0.04 + 0.96 * pow(1.0 - max(abs(dot(ng, view)), 0.02), 5.0));
            let m = reflect(-view, ng);
            var clear_seen = reflected(v.world, ng, m, 0.04, view);
            if (MIRROR_STEPS > 0 && !drawn && once > 0.02) {
                let s = mirror(v.world + ng * 0.01, m, pixel_noise(pixel));
                clear_seen = mix(clear_seen, s.rgb, s.w);
            }
            c = c * (1.0 - once) + clear_seen * once * occl * frame.effects.z;
        }
    }
    if ((FINISH || SOFT_INSIDE) && !CAPTURE) {
        c += gloss * frame.effects.z + around * fibre * sheen * pow(1.0 - nv, 3.0) * 0.55 * occl;
        // Light from behind shows through at thin edges.
        c += around * albedo * fibre * scatter * pow(1.0 - nv, 2.0) * 0.5;
    }
    if (frame.shading.w > 0.0 && !CAPTURE) {
        let rim = smoothstep(0.55, 0.75, 1.0 - nv) * saturate(n.y * 0.5 + 0.6);
        c += (around + 0.08) * albedo * rim * frame.shading.w * 2.5;
    }

    c += shine;

    // The element: deep at the edge, mid in the body, hot only in the thinnest line.
    c += ember(a.w, o, v.world);
    // Seen from behind, a probe is inside something and must not be used.
    // A number that is none would count as the brightest light there is, and shine on everything around.
    if (CAPTURE) { return vec4(select(vec3(0.0), min(c, vec3(500.0)), c >= vec3(0.0)), select(0.0, 1.0, front || CUTOUT)); }
    return vec4(min(air(c, v.world, view, dist, pixel), vec3(5000.0)), 1.0);
}

fn ember(strength: f32, o: Instance, world: vec3<f32>) -> vec3<f32> {
    if (strength <= 0.004 || o.scale_glow.w <= 0.0) { return vec3(0.0); }
    let pulse = 0.88 + 0.12 * sin(eye.cam.w * 1.3 + world.y * 3.0 + world.x * 2.0);
    let g = strength * pulse;
    let kind = (o.tag.z & 255u) * 3u;
    let deep = frame.elements[kind].rgb;
    let mid = frame.elements[kind + 1u].rgb;
    let hot = frame.elements[kind + 2u].rgb;
    let e = mix(mix(deep * 0.6, mid * 2.4, smoothstep(0.15, 0.70, g)), hot * 5.0, smoothstep(0.86, 1.0, g));
    return e * smoothstep(0.0, 0.5, g) * o.scale_glow.w;
}

/// Where a point lies on its surface, for what is drawn on top of materials.
struct Place { at: vec2<f32>, side: vec3<f32>, up: vec3<f32>, dots: f32, size: f32, seed: f32, even: f32 };
fn on_surface(v: V, o: Instance, ng: vec3<f32>) -> Place {
    // Land is no object, so it counts from the middle of the world.
    let land = o.scale_glow.x == 0.0;
    var p = v.world; var m = ng;
    if (!land) { p = v.local; m = rotate(vec4(-o.rot.xyz, o.rot.w), ng); }
    let a = abs(m);
    var at = p.xz; var side = vec3(1.0, 0.0, 0.0); var up = vec3(0.0, 0.0, 1.0);
    if (a.x > a.y && a.x >= a.z) { at = p.zy; side = vec3(0.0, 0.0, 1.0); up = vec3(0.0, 1.0, 0.0); }
    else if (a.z > a.y) { at = p.xy; up = vec3(0.0, 1.0, 0.0); }
    if (!land) { side = rotate(o.rot, side); up = rotate(o.rot, up); }
    let s = o.scale_glow.xyz;
    return Place(at, side, up, max(length(dpdx(v.world)), length(dpdy(v.world))), select(max(s.x, max(s.y, s.z)), 1000.0, land), select(o.pos.w, 0.0, land), smoothstep(0.80, 0.94, max(a.x, max(a.y, a.z))));
}
struct Skinned { albedo: vec3<f32>, rough: f32, metal: f32, cavity: f32, n: vec3<f32> };

/// How much light a material lets in.
fn softness(mat_id: u32) -> f32 {
    if (PICTURES) { return 0.8; }
    switch mat_id {
        case 9u: { return 1.0; }          // plain
        case 6u, 8u: { return 0.8; }      // ceramic, polymer
        case 10u, 15u: { return 0.5; }    // plaster, grass
        case 7u: { return 0.25; }         // wood
        default: { return 0.12; }
    }
}

/// Dust that settles, smudges from hands, and fine scratches.
fn scuffs(s: ptr<function, Skinned>, on: Place, ng: vec3<f32>) {
    let much = frame.worn.x;
    let q = on.at + on.seed * 7.3;
    let wide = noise2(q * 2.3) * 0.55 + noise2(q * 6.1 + 5.0) * 0.45;
    // Hands and boots leave it shinier here and duller there.
    let smudge = noise2(q * 9.0 + 31.0) * 0.6 + noise2(q * 23.0 + 11.0) * 0.4 - 0.5;
    (*s).rough = clamp((*s).rough + smudge * 0.42 * much, 0.06, 1.0);
    // Scratches, one or none in each small square. They fade before they are thinner than a pixel.
    let seen = saturate(1.5 - on.dots / 0.0016);
    if (seen > 0.0) {
        for (var i = 0u; i < 2u; i++) {
            let k = f32(i);
            let c = q * (7.0 + 6.0 * k) + k * 17.0;
            let id = floor(c);
            let h = hash2(id + 3.0 + k * 41.0);
            if (h > 0.25 + 0.5 * much) { continue; }
            let turn = hash2(id + 77.0) * 6.2832;
            let way = vec2(cos(turn), sin(turn));
            let f = fract(c) - 0.5 - (vec2(hash2(id + 13.0), hash2(id + 29.0)) - 0.5) * 0.3;
            let along = dot(f, way);
            let across = dot(f, vec2(-way.y, way.x)) + along * along * (hash2(id + 51.0) - 0.5) * 0.8;
            let pixel = on.dots * (7.0 + 6.0 * k);
            let line = smoothstep(0.35, 0.12, abs(along)) * (1.0 - smoothstep(0.003, 0.006 + pixel, abs(across))) * seen * much;
            (*s).albedo = mix((*s).albedo, (*s).albedo * 1.35 + 0.02, line * 0.7);
            (*s).rough = mix((*s).rough, 0.62, line * 0.6);
            (*s).n = normalize((*s).n + (on.side * -way.y + on.up * way.x) * sign(across) * line * 0.25);
        }
    }
    let lies = smoothstep(0.30, 0.95, ng.y) * 0.60 + 0.06;
    let grains = mix(1.0, 0.6 + 0.8 * hash2(floor(q * 900.0)), saturate(1.4 - on.dots * 900.0));
    let dust = saturate(lies * smoothstep(0.35, 0.80, wide) * grains) * much * 0.45;
    (*s).albedo = mix((*s).albedo, vec3(0.27, 0.25, 0.22), dust);
    (*s).rough = mix((*s).rough, 0.92, dust);
    (*s).metal *= 1.0 - dust * 0.8;
}

/// Gaps between plates, with small bolts, in things that were built: metal, plastic, ceramic and plain colours.
fn seams(s: ptr<function, Skinned>, on: Place, mat_id: u32) {
    let built = select(mat_id == 3u || mat_id == 4u || mat_id == 5u || mat_id == 6u || mat_id == 8u || mat_id == 9u, (*s).metal > 0.4, PICTURES);
    let much = frame.worn.z;
    if (!built || on.size < 0.3) { return; }
    // Small things have small panels.
    let size = min(frame.worn.w, on.size * 0.45);
    var p = on.at / size + 0.5;
    let row = floor(p.y);
    p.x = p.x * 0.72 + hash2(vec2(row, 3.0)) * 3.0;
    let column = floor(p.x);
    let id = vec2(column, row);
    let f = fract(p);
    // Some are cut in half, either way.
    var gap = vec2(min(f.x, 1.0 - f.x) / 0.72, min(f.y, 1.0 - f.y));
    var way = vec2(sign(f.x - 0.5), sign(f.y - 0.5));
    var part = 0.0;
    let split = hash2(id + 19.0);
    if (split > 0.72) { let d = f.x - 0.5; part = step(0.0, d); if (abs(d) / 0.72 < gap.x) { gap.x = abs(d) / 0.72; way.x = -sign(d); } }
    else if (split > 0.5) { let d = f.y - 0.5; part = step(0.0, d); if (abs(d) < gap.y) { gap.y = abs(d); way.y = -sign(d); } }
    let d = gap * size;
    let near = min(d.x, d.y);
    let half = min(0.0022, size * 0.008);
    let thin = half / (half + on.dots * 0.5);
    let line = (1.0 - smoothstep(half, half + on.dots, near)) * thin * much;
    let shoulder = (1.0 - smoothstep(half, half * 3.5 + on.dots, near)) * thin * much * (1.0 - line);
    let toward = select(on.up * way.y, on.side * way.x, d.x < d.y);
    (*s).n = normalize((*s).n + toward * shoulder * 0.55);
    // No two plates are quite the same.
    let own = hash2(id * 3.0 + part * 7.0 + 5.0) - 0.5;
    (*s).albedo *= 1.0 + own * 0.16 * much;
    (*s).rough = clamp((*s).rough + own * 0.14 * much, 0.04, 1.0);
    let bolt = length(d - vec2(size * 0.055));
    let r = size * 0.011;
    if (split < 0.5 && bolt < r + on.dots) {
        let lift = (1.0 - smoothstep(r * 0.8, r + on.dots, bolt)) * r / (r + on.dots * 0.5) * much;
        let out = (d - vec2(size * 0.055)) / max(bolt, 1e-5) * -way;
        (*s).n = normalize((*s).n + (on.side * out.x + on.up * out.y) * lift * smoothstep(r * 0.3, r, bolt) * 0.8);
        (*s).cavity *= 1.0 - 0.4 * lift * smoothstep(r * 0.6, r, bolt);
    }
    (*s).albedo *= 1.0 - 0.86 * line;
    (*s).cavity *= 1.0 - 0.8 * line;
    (*s).rough = mix((*s).rough, 0.8, line);
}

/// A bar around the middle, for painted signs.
fn bar(p: vec2<f32>, size: vec2<f32>, soft: f32) -> f32 {
    let d = abs(p) - size;
    return 1.0 - smoothstep(-soft, soft, max(d.x, d.y));
}
fn digit(p: vec2<f32>, n: u32, soft: f32) -> f32 {
    // Seven bars, as on old clocks.
    var lit = array<u32, 10>(0x77u, 0x24u, 0x5du, 0x6du, 0x2eu, 0x6bu, 0x7bu, 0x25u, 0x7fu, 0x6fu);
    let on = lit[n % 10u];
    var m = 0.0;
    if ((on & 1u) != 0u) { m = max(m, bar(p - vec2(0.0, 0.30), vec2(0.15, 0.045), soft)); }
    if ((on & 2u) != 0u) { m = max(m, bar(p - vec2(-0.14, 0.15), vec2(0.045, 0.14), soft)); }
    if ((on & 4u) != 0u) { m = max(m, bar(p - vec2(0.14, 0.15), vec2(0.045, 0.14), soft)); }
    if ((on & 8u) != 0u) { m = max(m, bar(p, vec2(0.13, 0.045), soft)); }
    if ((on & 16u) != 0u) { m = max(m, bar(p - vec2(-0.14, -0.15), vec2(0.045, 0.14), soft)); }
    if ((on & 32u) != 0u) { m = max(m, bar(p - vec2(0.14, -0.15), vec2(0.045, 0.14), soft)); }
    if ((on & 64u) != 0u) { m = max(m, bar(p - vec2(0.0, -0.30), vec2(0.15, 0.045), soft)); }
    return m;
}

/// Stains, cracks and painted signs, at most one in each square of two metres.
fn decals(s: ptr<function, Skinned>, on: Place, world: vec3<f32>, ng: vec3<f32>) {
    let wide = 2.1;
    let q = on.at / wide + on.seed;
    let id = floor(q);
    let chance = hash2(id + 7.0 + on.seed);
    if (chance > frame.marks.x) { return; }
    let level = abs(ng.y) > 0.6;
    let size = 0.45 + 0.5 * hash2(id + 23.0);
    let middle = (vec2(hash2(id + 31.0), hash2(id + 47.0)) - 0.5) * (1.0 - size);
    var p = (fract(q) - 0.5 - middle) / size * 2.0;   // from -1 to 1
    if (max(abs(p.x), abs(p.y)) >= 1.0) { return; }
    let pixel = on.dots / (wide * size * 0.5);
    let kind = hash2(id + 59.0);
    let ragged = noise2(on.at * 5.0 + 3.0) * 0.5 + noise2(on.at * 14.0) * 0.3 + noise2(on.at * 41.0) * 0.2;
    if (hash2(id + 71.0) < frame.marks.y) {
        // On floors they may lie any way round, on walls they stand upright.
        if (level) {
            let t = floor(hash2(id + 83.0) * 4.0);
            if (t == 1.0) { p = vec2(-p.y, p.x); } else if (t == 2.0) { p = -p; } else if (t == 3.0) { p = vec2(p.y, -p.x); }
        }
        // Which way the side runs depends on the face. Signs must not read backwards.
        if (dot(cross(on.side, on.up), ng) < 0.0) { p.x = -p.x; }
        let soft = pixel + 0.012;
        var ink = vec3(0.72, 0.70, 0.66);
        var m = 0.0;
        if (kind < 0.25) {
            // Stripes of warning.
            ink = vec3(0.70, 0.42, 0.03);
            let band = bar(p, vec2(0.9, 0.22), soft);
            let stripe = smoothstep(-soft * 3.0, soft * 3.0, abs(fract(p.x * 2.2 + p.y * 2.2) - 0.5) - 0.25);
            ink = mix(vec3(0.02), ink, stripe);
            m = band;
        } else if (kind < 0.5) {
            // An arrow.
            let head = 1.0 - smoothstep(-soft, soft, abs(p.x) - (0.62 - p.y) * 0.75);
            m = max(bar(p + vec2(0.0, 0.3), vec2(0.13, 0.45), soft), head * step(0.05, p.y));
        } else if (kind < 0.8) {
            let n = u32(fract(hash2(id + 97.0) * 7.7 + on.seed * 1.37) * 99.0);
            m = max(digit((p + vec2(0.34, 0.0)) / 1.5, n / 10u, soft), digit((p - vec2(0.34, 0.0)) / 1.5, n % 10u, soft));
        } else {
            // A ring with a bar.
            ink = vec3(0.50, 0.045, 0.03);
            let r = length(p);
            m = max((1.0 - smoothstep(-soft, soft, abs(r - 0.62) - 0.09)), bar(vec2(p.x + p.y, p.y - p.x) * 0.707, vec2(0.6, 0.07), soft));
        }
        // Paint comes off, first where the ground is rough.
        m *= smoothstep(0.22, 0.42, ragged + (*s).cavity * 0.18) * 0.9 * on.even;
        (*s).albedo = mix((*s).albedo, ink * (0.75 + 0.35 * ragged), m);
        (*s).rough = mix((*s).rough, 0.55, m * 0.8);
        (*s).metal *= 1.0 - m;
        return;
    }
    let r = length(p);
    if (kind < 0.35) {
        // A crack, with one that leaves it.
        let t = hash2(id + 83.0) * 6.2832;
        let c = vec2(p.x * cos(t) - p.y * sin(t), p.x * sin(t) + p.y * cos(t));
        let bend = (noise2(vec2(c.x * 3.0, id.x)) - 0.5) * 0.5 + (noise2(vec2(c.x * 11.0, id.y)) - 0.5) * 0.14 + (noise2(vec2(c.x * 37.0, 5.0)) - 0.5) * 0.04;
        let side = c.y - 0.1 - c.x * 0.9 - (noise2(vec2(c.x * 9.0, 9.0)) - 0.5) * 0.2;
        let taper = saturate(1.0 - abs(c.x) * 1.05);
        let w = 0.012 * taper + 0.001;
        var line = (1.0 - smoothstep(w, w + pixel, abs(c.y - bend))) * w / (w + pixel * 0.5) * step(0.001, taper);
        if (c.x > 0.1 && c.x < 0.6) { line = max(line, (1.0 - smoothstep(w * 0.7, w * 0.7 + pixel, abs(side - bend * 0.3))) * 0.8); }
        // Metal bends, it doesn't crack.
        line *= (1.0 - (*s).metal) * on.even;
        (*s).albedo *= 1.0 - 0.82 * line;
        (*s).cavity *= 1.0 - 0.8 * line;
        return;
    }
    var m = 0.0;
    var dirt = vec3(0.045, 0.036, 0.026);
    var shiny = 0.9;
    if (!level && kind < 0.75) {
        // Runs down a wall from where water comes out, red on metal.
        let along = (0.85 - p.y) / 1.7;
        let lane = noise2(vec2(p.x * 9.0 + id.x * 5.0, p.y * 0.7)) * 0.7 + noise2(vec2(p.x * 24.0, p.y * 1.3)) * 0.3;
        m = smoothstep(0.35, 0.7, lane) * smoothstep(0.75, 0.1, abs(p.x)) * smoothstep(0.0, 0.06, along) * smoothstep(1.0, 0.15, along) * 0.85;
        dirt = mix(dirt, vec3(0.20, 0.065, 0.018), (*s).metal);
    } else if (level && kind < 0.65) {
        // Oil.
        m = smoothstep(0.02, -0.02 - pixel, r - 0.35 - 0.55 * ragged) * 0.92;
        m = max(m, 0.45 * smoothstep(0.25, 0.0, r - 0.35 - 0.55 * ragged));
        dirt = vec3(0.012, 0.011, 0.011);
        shiny = 0.14;
    } else {
        // Dirt that was spilled and trodden in.
        m = smoothstep(0.42, 0.72, ragged + 0.30 - r * 0.62) * smoothstep(1.0, 0.7, r) * 0.8;
    }
    m *= on.even;
    (*s).albedo = mix((*s).albedo, dirt * (0.6 + 0.8 * ragged), m);
    (*s).rough = mix((*s).rough, shiny, m);
    (*s).metal *= 1.0 - m * 0.9;
}

/// Where the surface ends nearby or bends away. xyz: the way over the edge, w: how clearly. `wide` is how far to look, in metres.
fn fall(world: vec3<f32>, wide: f32, pixel: vec2<f32>) -> vec4<f32> {
    let flat_n = cross(dpdy(world), dpdx(world));
    let to = world - eye.cam.xyz;
    let forward = cross(frame.up.xyz, frame.right.xyz);
    let far = dot(to, forward);
    let scale = frame.screen.y / (2.0 * frame.up.w * max(far, 0.05));
    let reach = clamp(wide * scale, 1.0, 40.0);
    // Far away an edge is thinner than a pixel, and fades.
    var clear = saturate(wide * scale * 0.8 - 0.25);
    if (clear <= 0.0) { return vec4(0.0); }
    let area = length(flat_n);
    if (area < 1e-12) { return vec4(0.0); }
    let n = flat_n / area;
    let plane = dot(to, n);
    // The rim of a ball is no edge, though it ends there on the picture.
    clear *= smoothstep(0.15, 0.5, abs(plane) / length(to));
    var way = vec3(0.0); var most = 0.0;
    let turn = (pixel_noise(pixel) + frame.shift.w * 0.618) * 0.7854;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.7854 + turn;
        let step = vec2(cos(a), sin(a)) * reach * select(1.0, 0.5, (i & 1) == 1);
        let at = vec2<i32>(pixel + step);
        if (any(at < vec2(0)) || any(vec2<f32>(at) >= frame.screen.xy)) { continue; }
        let z = 0.05 / max(textureLoad(pre_depth, at, 0), 1e-7);
        let clip = (vec2<f32>(at) + 0.5) * frame.screen.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0) - frame.shift.xy;
        let ray = forward + frame.right.xyz * clip.x * frame.right.w + frame.up.xyz * clip.y * frame.up.w;
        let down = dot(ray, n);
        // How far behind the plane of this surface the thing there is, along its normal.
        let depth = plane - z * down;
        let behind = select(-depth, depth, plane < 0.0);
        let most_here = reach / scale * select(1.0, 0.5, (i & 1) == 1);
        let k = smoothstep(0.12, 0.55, behind / most_here) * select(0.65, 1.0, (i & 1) == 1);
        if (k > 0.0) {
            let t = plane / select(down, -1e-4, abs(down) < 1e-4);
            let along = ray * t - to;
            way += along / max(length(along), 1e-5) * k;
            most = max(most, k);
        }
    }
    return vec4(way * 0.3, most) * clear;
}

/// Any direction along a surface.
fn t_of(n: vec3<f32>) -> vec3<f32> { return normalize(cross(n, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(n.x) > 0.7))); }

/// Leave out what is cut away. Smaller copies of a picture blur its holes, so far away a little more is kept.
fn cut(alpha: f32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) {
    let size = vec2<f32>(textureDimensions(skin_color));
    let level = max(0.5 * log2(max(dot(dx * size, dx * size), dot(dy * size, dy * size))), 0.0);
    if (alpha * (1.0 + level * 0.22) < 0.5) { discard; }
}

/// Half the size of the picture, so take only the samples that belong to this surface.
fn near_occlusion(pixel: vec2<f32>, dist: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(occlusion_tex));
    let at = pixel * frame.screen.zw * vec2<f32>(size) - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    var sum = 0.0; var weights = 0.0001;
    for (var i = 0; i < 4; i++) {
        let o = vec2(i & 1, i >> 1u);
        let s = textureLoad(occlusion_tex, clamp(base + o, vec2(0), size - 1), 0);
        let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)) * (0.0005 + exp(-abs(s.y - dist) / (0.02 * dist + 0.01)));
        sum += s.x * w; weights += w;
    }
    return sum / weights;
}

/// The light shafts are a quarter of the size, so take only the samples that end at the same distance.
/// Otherwise edges in front of bright mist look like stairs.
fn shafts_at(pixel: vec2<f32>, z: f32) -> vec4<f32> {
    let uv = pixel * frame.screen.zw;
    // Nearly everywhere nothing ends nearby, and the card can mix them by itself.
    if (all(textureGather(3, shafts_tex, soft, uv) >= vec4(0.0))) { return textureSampleLevel(shafts_tex, soft, uv, 0.0); }
    let size = vec2<f32>(textureDimensions(shafts_tex));
    let at = uv * size - 0.5;
    let base = floor(at);
    let f = at - base;
    var sum = vec4(0.0); var weights = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2(f32(i & 1), f32(i >> 1u));
        let q = clamp(base + o, vec2(0.0), size - 1.0);
        let there = 0.05 / max(textureLoad(pre_depth, vec2<i32>((q + 0.5) / size * frame.screen.xy), 0), 1e-6);
        let w = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y) * (0.0005 + exp(-abs(min(there, 90.0) - min(z, 90.0)) / (0.05 * min(z, 90.0) + 0.05)));
        let s = textureLoad(shafts_tex, vec2<i32>(q), 0);
        sum += vec4(s.rgb, abs(s.w)) * w; weights += w;
    }
    return sum / max(weights, 1e-6);
}

// Mist that is thicker near the floor, lit by the lamps it hangs around.
fn air(color: vec3<f32>, world: vec3<f32>, view: vec3<f32>, dist: f32, pixel: vec2<f32>) -> vec3<f32> {
    var out = color;
    if (frame.weather.w > 0.0) {
        // Far things fade into the sky.
        let far = 1.0 - exp(-pow(dist * frame.weather.w * 0.0016, 1.3));
        out = mix(out, clear_sky(normalize(vec3(-view.x, max(-view.y, 0.02), -view.z))), far);
    }
    if (SHAFTS) {
        let s = shafts_at(pixel, dot(-view * dist, cross(frame.up.xyz, frame.right.xyz)));
        return out * s.w + s.rgb;
    }
    let low = exp(-max(min(world.y, eye.cam.y), 0.0) * 0.8);
    let k = frame.mist.w * (0.35 + low);
    let seen = exp(-k * dist);
    var lit = frame.mist.rgb * (1.0 - seen);
    let count = u32(frame.misc.y);
    for (var i = 0u; i < count; i++) { lit += lamp_glow(frame.lights[i], view, dist) * k * 0.035; }
    return out * seen + lit;
}

/// Exact sum of a lamp's glow along the line of sight.
fn lamp_glow(l: Light, view: vec3<f32>, dist: f32) -> vec3<f32> {
    let q = eye.cam.xyz - l.pos_range.xyz;
    let bq = dot(-view, q);
    let s = 1.0 / sqrt(max(dot(q, q) - bq * bq, 0.0) + 0.09);
    var g = s * (atan((dist + bq) * s) - atan(bq * s));
    if (l.color_kind.w > 0.5) {
        let near = eye.cam.xyz - view * clamp(-bq, 0.0, dist);
        let to = normalize(near - l.pos_range.xyz + vec3(0.0, -0.001, 0.0));
        g *= 0.12 + 0.88 * smoothstep(l.dir_cos.w - 0.12, l.extra.x, dot(to, l.dir_cos.xyz));
        g *= 0.22;
    }
    return l.color_kind.rgb * g;
}

@fragment fn fs_nothing() {}

// Shadow maps and the first pass: position only.
@vertex fn vs_depth(@location(5) i: u32, @location(0) pos: vec3<f32>) -> @invariant @builtin(position) vec4<f32> {
    let o = instances[i];
    return eye.view_proj * vec4(o.pos.xyz + rotate(o.rot, pos * o.scale_glow.xyz), 1.0);
}

// First pass for effects that need to know the picture: direction of surfaces, and which object it is.
struct N { @invariant @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32>, @location(1) @interpolate(flat) id: u32 };
fn plain_vertex(i: u32, pos: vec3<f32>, normal: vec3<f32>, part: u32) -> N {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    let world = o.pos.xyz + rotate(o.rot, pos * s);
    // Leaves have the number 0, so that no lines are drawn between them.
    let leaf = (part >> 28u) == 9u;
    return N(eye.view_proj * vec4(world, 1.0), rotate(o.rot, normalize(normal / s)), select((i * 73u + (part & 0xffffffu) % 251u) % 255u + 1u, 0u, leaf));
}
@vertex fn vs_pre(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(4) part: u32) -> N {
    return plain_vertex(i, pos, normal, part);
}
@fragment fn fs_pre(v: N) -> @location(0) vec4<f32> {
    return vec4(normalize(v.normal) * 0.5 + 0.5, f32(v.id) / 255.0);
}

// The same two for things with parts cut away.
struct C { @invariant @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) normal: vec3<f32>, @location(2) @interpolate(flat) id: u32 };
fn cut_vertex(i: u32, pos: vec3<f32>, normal: vec3<f32>, tangent: vec3<f32>, uv: vec2<f32>, part: u32) -> C {
    let o = instances[i];
    let s = o.scale_glow.xyz;
    let at = picture_at(uv, part, vec2(length(tangent * s), length(cross(normal, tangent) * s)));
    let clip = eye.view_proj * vec4(o.pos.xyz + rotate(o.rot, pos * s), 1.0);
    return C(clip, at, rotate(o.rot, normalize(normal / s)), 0u);
}
@vertex fn vs_depth_cut(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32) -> C { return cut_vertex(i, pos, normal, tangent, uv, part); }
@fragment fn fs_depth_cut(v: C) { cut(textureSample(skin_color, skin_samp, v.uv).w, v.uv, dpdx(v.uv), dpdy(v.uv)); }
@vertex fn vs_pre_cut(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32) -> C { return cut_vertex(i, pos, normal, tangent, uv, part); }
@fragment fn fs_pre_cut(v: C, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    cut(textureSample(skin_color, skin_samp, v.uv).w, v.uv, dpdx(v.uv), dpdy(v.uv));
    return vec4(normalize(v.normal) * select(-0.5, 0.5, front) + 0.5, f32(v.id) / 255.0);
}

// The first pass when earlier pictures are used too: it also tells how far each pixel has moved.
struct M {
    @invariant @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) normal: vec3<f32>, @location(2) @interpolate(flat) id: u32,
    @location(3) old: vec3<f32>,
};
struct Moved { @location(0) normal: vec4<f32>, @location(1) by: vec2<f32> };
// `pos` is where the corner was, because figures also move by themselves.
fn old_place(i: u32, pos: vec3<f32>) -> vec3<f32> {
    let o = before_now[i];
    return (frame.prev_view_proj * vec4(o.pos.xyz + rotate(o.rot, pos * o.scale_glow.xyz), 1.0)).xyw;
}
fn moved(v: M, normal: vec3<f32>) -> Moved {
    let here = v.clip.xy * frame.screen.zw - vec2(frame.shift.x, -frame.shift.y) * 0.5;
    let old = vec2(v.old.x, -v.old.y) / v.old.z * 0.5 + 0.5;
    return Moved(vec4(normal * 0.5 + 0.5, f32(v.id) / 255.0), old - here);
}
@vertex fn vs_move(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(4) part: u32, @location(6) old: vec3<f32>) -> M {
    let n = plain_vertex(i, pos, normal, part);
    return M(n.clip, vec2(0.0), n.normal, n.id, old_place(i, old));
}
@fragment fn fs_move(v: M) -> Moved { return moved(v, normalize(v.normal)); }
@vertex fn vs_move_cut(@location(5) i: u32, @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) tangent: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) part: u32, @location(6) old: vec3<f32>) -> M {
    let c = cut_vertex(i, pos, normal, tangent, uv, part);
    return M(c.clip, c.uv, c.normal, c.id, old_place(i, old));
}
@fragment fn fs_move_cut(v: M, @builtin(front_facing) front: bool) -> Moved {
    cut(textureSampleBias(skin_color, skin_samp, v.uv, frame.shift.z).w, v.uv, dpdx(v.uv), dpdy(v.uv));
    return moved(v, normalize(v.normal) * select(-1.0, 1.0, front));
}

// The sky behind everything.
struct S { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> S {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return S(vec4(p, 0.0, 1.0), p);
}
@fragment fn fs_sky(s: S) -> @location(0) vec4<f32> {
    let forward = cross(frame.up.xyz, frame.right.xyz);
    let at = s.at - frame.shift.xy;
    let dir = normalize(forward + frame.right.xyz * at.x * frame.right.w + frame.up.xyz * at.y * frame.up.w);
    var c = sky(dir, true);
    if (SHAFTS) {
        let m = shafts_at(s.clip.xy, 1000.0);
        c = c * m.w + m.rgb;
    }
    return vec4(c, 1.0);
}
// The sky around a probe. Its picture is square, and the matrix tells where it looks.
@fragment fn fs_sky_probe(s: S) -> @location(0) vec4<f32> {
    let m = eye.view_proj;
    let right = vec3(m[0].x, m[1].x, m[2].x);
    let up = vec3(m[0].y, m[1].y, m[2].y);
    let forward = vec3(m[0].w, m[1].w, m[2].w);
    return vec4(sky(normalize(forward + right * s.at.x + up * s.at.y), false), 1.0);
}
