// How deep the image is at a few of its points.
@group(0) @binding(0) var<uniform> p: array<vec4i, 32>;
@group(0) @binding(1) var t_depth: texture_depth_2d;
@group(0) @binding(2) var<storage, read_write> r: array<f32>;

@compute @workgroup_size(32) fn cs(@builtin(global_invocation_id) i: vec3u) {
    r[i.x] = textureLoad(t_depth, p[i.x].xy, 0);
}
