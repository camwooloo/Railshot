struct Light {
    pos_range: vec4<f32>,
    color_kind: vec4<f32>,   // w: 0 point, 1 spot
    dir_cos: vec4<f32>,      // w: cosine of the cone's edge
    extra: vec4<f32>,        // x: cosine of the inner cone, y: 1 if it casts the shadow map
};
struct Frame {
    view_proj: mat4x4<f32>,
    shadow_proj: mat4x4<f32>,
    cam: vec4<f32>,          // w: time in seconds
    right: vec4<f32>,
    up: vec4<f32>,
    ambient: vec4<f32>,      // rgb
    mist: vec4<f32>,         // w: density
    misc: vec4<f32>,         // x: dust, y: light count, z: glow source count, w: shadow texel size
    room_min: vec4<f32>,
    room_max: vec4<f32>,
    lights: array<Light, 16>,
    glows: array<vec4<f32>, 8>, // position, and size + 100 * element, of things that throw embers
    materials: array<vec4<f32>, 16>, // tile size in metres, metalness, edge wear, normal strength
    detail: array<vec4<f32>, 16>,    // x: 1 / average brightness
    elements: array<vec4<f32>, 48>,  // deep, mid and hot colour of each element
};
struct Instance {
    pos: vec4<f32>,          // w: texture offset
    rot: vec4<f32>,
    scale_glow: vec4<f32>,
    tag: vec4<u32>,          // material, edge kind (0 none, 1 box, 2 cylinder), element, colour
};
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;

fn unpack(c: u32) -> vec3<f32> {
    let s = vec3<f32>((vec3(c) >> vec3(16u, 8u, 0u)) & vec3(255u)) / 255.0;
    return select(pow((s + 0.055) / 1.055, vec3(2.4)), s / 12.92, s <= vec3(0.04045));
}
fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
