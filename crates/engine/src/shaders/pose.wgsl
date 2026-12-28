// Moves the corners of a figure to where its bones are.
// The result is an ordinary mesh, so drawing, shadows and rays need to know nothing about bones.

struct Figure {
    // First corner of the resting shape, and of the figure.
    rest: u32,
    now: u32,
    // From the figure to its shape in the last picture.
    before: u32,
    count: u32,
    shares: u32,
    joints: u32,
    // Nothing is known about where it was.
    fresh: u32,
    spare: u32,
    size: vec4<f32>,
};
@group(0) @binding(0) var<uniform> f: Figure;
@group(0) @binding(1) var<storage, read_write> corners: array<u32>;
@group(0) @binding(2) var<storage, read> shares: array<u32>;
@group(0) @binding(3) var<storage, read> joints: array<vec4<f32>>;

// Numbers in one corner: place, normal, direction, picture, part.
const EACH = 12u;

fn fetch(at: u32) -> vec3<f32> { return bitcast<vec3<f32>>(vec3(corners[at], corners[at + 1u], corners[at + 2u])); }
fn store(at: u32, v: vec3<f32>) {
    let b = bitcast<vec3<u32>>(v);
    corners[at] = b.x;
    corners[at + 1u] = b.y;
    corners[at + 2u] = b.z;
}

@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.count) { return; }
    let src = (f.rest + id.x) * EACH;
    let to = (f.now + id.x) * EACH;
    let old = to + f.before * EACH;
    let s = (f.shares + id.x) * 3u;
    let who = vec4(shares[s] & 0xffffu, shares[s] >> 16u, shares[s + 1u] & 0xffffu, shares[s + 1u] >> 16u);
    var part = unpack4x8unorm(shares[s + 2u]);
    part /= part.x + part.y + part.z + part.w;
    var rows = array<vec4<f32>, 3>(vec4(0.0), vec4(0.0), vec4(0.0));
    for (var i = 0u; i < 4u; i++) {
        if (part[i] > 0.0) {
            let j = (f.joints + who[i]) * 3u;
            rows[0] += joints[j] * part[i];
            rows[1] += joints[j + 1u] * part[i];
            rows[2] += joints[j + 2u] * part[i];
        }
    }
    // Bones know metres. Meshes are kept in a cube of one metre, with directions made to fit.
    let p = vec4(fetch(src) * f.size.xyz, 1.0);
    let place = vec3(dot(rows[0], p), dot(rows[1], p), dot(rows[2], p)) / f.size.xyz;
    let n = fetch(src + 3u) / f.size.xyz;
    let t = fetch(src + 6u) * f.size.xyz;
    let normal = vec3(dot(rows[0].xyz, n), dot(rows[1].xyz, n), dot(rows[2].xyz, n)) * f.size.xyz;
    let along = vec3(dot(rows[0].xyz, t), dot(rows[1].xyz, t), dot(rows[2].xyz, t)) / f.size.xyz;
    if (f.fresh == 1u) { store(old, place); } else { store(old, fetch(to)); }
    store(to, place);
    store(to + 3u, normal / max(length(normal), 1e-12));
    store(to + 6u, along / max(length(along), 1e-12));
}
