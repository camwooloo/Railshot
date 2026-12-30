// Moves the corners of a figure to where its bones are.
// The result is an ordinary mesh, so drawing, shadows and rays need to know nothing about bones.

struct Figure {
    // First corner of the resting shape, and of the figure.
    rest: u32,
    now: u32,
    count: u32,
    shares: u32,
    joints: u32,
    size: vec4<f32>,
};
// Figures of one model are worked out together. Which of the list comes first.
@group(0) @binding(0) var<uniform> first: vec4<u32>;
@group(0) @binding(1) var<storage, read_write> corners: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> shares: array<u32>;
@group(0) @binding(3) var<storage, read> joints: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read> figures: array<Figure>;

// One corner is three of these: place and normal x, normal y z and direction x y, direction z and picture and part.
// Whole blocks are several times faster than single numbers.
const EACH = 3u;

struct Rows { x: vec4<f32>, y: vec4<f32>, z: vec4<f32> };
fn joint(i: u32, part: f32) -> Rows { return Rows(joints[i * 3u] * part, joints[i * 3u + 1u] * part, joints[i * 3u + 2u] * part); }
fn plus(a: Rows, b: Rows) -> Rows { return Rows(a.x + b.x, a.y + b.y, a.z + b.z); }

@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = figures[first.x + id.y];
    if (id.x >= f.count) { return; }
    let src = (f.rest + id.x) * EACH;
    let to = (f.now + id.x) * EACH;
    let s = (f.shares + id.x) * 3u;
    let who = vec4(shares[s] & 0xffffu, shares[s] >> 16u, shares[s + 1u] & 0xffffu, shares[s + 1u] >> 16u);
    var part = unpack4x8unorm(shares[s + 2u]);
    part /= part.x + part.y + part.z + part.w;
    var rows = joint(f.joints + who.x, part.x);
    if (part.y > 0.0) { rows = plus(rows, joint(f.joints + who.y, part.y)); }
    if (part.z > 0.0) { rows = plus(rows, joint(f.joints + who.z, part.z)); }
    if (part.w > 0.0) { rows = plus(rows, joint(f.joints + who.w, part.w)); }
    let a = corners[src];
    let b = corners[src + 1u];
    let c = corners[src + 2u];
    // Bones know metres. Meshes are kept in a cube of one metre, with directions made to fit.
    let p = vec4(bitcast<vec3<f32>>(a.xyz) * f.size.xyz, 1.0);
    let place = vec3(dot(rows.x, p), dot(rows.y, p), dot(rows.z, p)) / f.size.xyz;
    let n = bitcast<vec3<f32>>(vec3(a.w, b.xy)) / f.size.xyz;
    let t = bitcast<vec3<f32>>(vec3(b.zw, c.x)) * f.size.xyz;
    let normal = vec3(dot(rows.x.xyz, n), dot(rows.y.xyz, n), dot(rows.z.xyz, n)) * f.size.xyz;
    let along = vec3(dot(rows.x.xyz, t), dot(rows.y.xyz, t), dot(rows.z.xyz, t)) / f.size.xyz;
    let first_block = vec4(bitcast<vec3<u32>>(place), bitcast<u32>(normal.x / max(length(normal), 1e-12)));
    let n2 = bitcast<vec3<u32>>(normal / max(length(normal), 1e-12));
    let t2 = bitcast<vec3<u32>>(along / max(length(along), 1e-12));
    // Whole corners, because gaps make the card several times slower.
    corners[to] = first_block;
    corners[to + 1u] = vec4(n2.yz, t2.xy);
    corners[to + 2u] = vec4(t2.z, c.yzw);
}
