// For graphics cards that can't follow rays, and when ray tracing is off.
fn traced_shadow(world: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, far: f32, size: f32, pixel: vec2<f32>) -> f32 { return 1.0; }
fn traced_mirror(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>, rough: f32, pixel: vec2<f32>) -> vec3<f32> { return vec3(0.0); }
