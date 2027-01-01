// corner, right, down: the rectangle in the world; q: exposure, 1 for an image without transparency, whose edges fade, and
// how much of the image is left out at each side
struct Screen { vp: mat4x4f, corner: vec4f, right: vec4f, down: vec4f, q: vec4f }

@group(0) @binding(0) var<uniform> c: Screen;
@group(1) @binding(0) var t_image: texture_2d<f32>;
@group(1) @binding(1) var s: sampler;

struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f, @location(1) at: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let at = vec2f(f32(i & 1), f32(i >> 1));
    let p = vec4f(c.corner.xyz + c.right.xyz * at.x + c.down.xyz * at.y, 1) * c.vp;
    return V(p, c.q.zw + at * (1 - 2 * c.q.zw), at);
}

// The inverse of soft_tone, so the video reaches the monitor with its own colors.
@fragment fn ps(i: V) -> @location(0) vec4f {
    let t = textureSample(t_image, s, i.uv);
    let image = c.q.y > 0;
    let a = select(t.a, 1., image);
    // like a feathered mask with round corners; .30 of the height at each side
    let inside = min(i.at, 1 - i.at) * vec2f(16. / 9, 1);
    let seen = select(1., smoothstep(0., 1., 1 - length(saturate(1 - inside / .30))), image);
    if a <= 0 { discard; }
    // the canvas already comes multiplied by its opacity; bright light fades as the eye sees it
    let y = from_monitor(min(t.rgb / a, vec3f(.985)) * seen);
    let k = max(y - .3256, vec3f(0));
    let high = (.226833 + .357881 * k) / (.701617 - k);
    let b = max(.0204999 - y, vec3f(0));
    let low = .0270874 - .112864 * b / (.11625 - b);
    let x = select(select((y + .0074) / 1.03, low, y < vec3f(.0204999)), high, y > vec3f(.3256));
    return vec4f(max(x, vec3f(0)) / c.q.x * a * saturate(seen * 6), a * seen);  // the curve gives a little light even to black
}

// Each smaller size of the canvas, from the one before.
@group(0) @binding(0) var t_larger: texture_2d<f32>;
@group(0) @binding(1) var s_larger: sampler;

struct W { @builtin(position) p: vec4f, @location(0) uv: vec2f }

@vertex fn vs_half(@builtin(vertex_index) i: u32) -> W {
    let uv = vec2f(f32(i << 1 & 2), f32(i & 2));
    return W(vec4f(uv * vec2f(2, -2) + vec2f(-1, 1), 0, 1), uv);
}

@fragment fn ps_half(i: W) -> @location(0) vec4f { return textureSampleLevel(t_larger, s_larger, i.uv, 0); }
