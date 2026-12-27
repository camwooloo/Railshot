// Turns small pictures of the surroundings into light. Runs only after the scene has changed.
struct Job { first: u32, count: u32, tile: u32, pad: u32, cells: vec4<u32> };
@group(0) @binding(0) var<uniform> job: Job;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var out_r: texture_storage_3d<rgba16float, write>;
@group(0) @binding(3) var out_g: texture_storage_3d<rgba16float, write>;
@group(0) @binding(4) var out_b: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var out_ok: texture_storage_3d<rgba16float, write>;

const PI = 3.14159265;

/// Direction of a point on a cube's side. The same as in `render.rs`: +X -X +Y -Y +Z -Z.
fn side(face: u32, p: vec2<f32>) -> vec3<f32> {
    switch face {
        case 0u: { return vec3(1.0, p.y, -p.x); }
        case 1u: { return vec3(-1.0, p.y, p.x); }
        case 2u: { return vec3(p.x, 1.0, -p.y); }
        case 3u: { return vec3(p.x, -1.0, p.y); }
        case 4u: { return vec3(p.x, p.y, 1.0); }
        default: { return vec3(-p.x, p.y, -1.0); }
    }
}

/// One probe: how much light arrives from everywhere, and from which side most of it comes.
@compute @workgroup_size(1) fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= job.count) { return; }
    var base = vec3(0.0);
    var x = vec3(0.0); var y = vec3(0.0); var z = vec3(0.0);
    var good = 0.0; var total = 0.0;
    for (var f = 0u; f < 6u; f++) { for (var j = 0u; j < job.tile; j++) { for (var i = 0u; i < job.tile; i++) {
        let p = (vec2(f32(i), f32(j)) + 0.5) / f32(job.tile) * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
        let d = side(f, p);
        let w = pow(dot(d, d), -1.5);
        let dir = normalize(d);
        let s = textureLoad(atlas, vec2(f * job.tile + i, id.x * job.tile + j), 0);
        let c = min(s.rgb, vec3(60.0)) * w;
        base += c; x += c * dir.x; y += c * dir.y; z += c * dir.z;
        good += s.a * w; total += w;
    }}}
    let n = job.first + id.x;
    let at = vec3(n % job.cells.x, (n / job.cells.x) % job.cells.y, n / (job.cells.x * job.cells.y));
    // Many backs of surfaces around: this probe is inside something.
    let ok = smoothstep(0.65, 0.9, good / total);
    // Light falling on a surface divided by pi, with the usual weights for a cosine.
    let k = ok / total;
    let m = 2.0 * k;
    textureStore(out_r, at, vec4(base.r * k, x.r * m, y.r * m, z.r * m));
    textureStore(out_g, at, vec4(base.g * k, x.g * m, y.g * m, z.g * m));
    textureStore(out_b, at, vec4(base.b * k, x.b * m, y.b * m, z.b * m));
    textureStore(out_ok, at, vec4(ok, 0.0, 0.0, 0.0));
}
