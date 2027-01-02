struct Frame {
    vp: mat4x4f,
    eye: vec4f,
    sun: vec4f,
    light: vec4f,
    mark: array<vec4f, 128>,
}

struct Paint {
    tint: vec4f,
    uses: vec4f,
}

@group(0) @binding(0) var<uniform> q: Frame;
@group(0) @binding(1) var<uniform> bone: array<mat4x4f, 160>;
@group(0) @binding(2) var<uniform> paint: Paint;
@group(1) @binding(0) var t_color: texture_2d<f32>;
@group(1) @binding(1) var t_nor: texture_2d<f32>;
@group(1) @binding(2) var t_mra: texture_2d<f32>;
@group(1) @binding(3) var t_aem: texture_2d<f32>;
@group(1) @binding(4) var s0: sampler;

struct V {
    @builtin(position) p: vec4f,
    @location(0) w: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
}

struct Corner {
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) o: vec4u,
    @location(4) k: vec4f,
}

fn corner(c: Corner) -> V {
    let m = bone[c.o.x] * c.k.x + bone[c.o.y] * c.k.y + bone[c.o.z] * c.k.z + bone[c.o.w] * c.k.w;
    var r: V;
    r.w = (m * vec4f(c.p, 1)).xyz;
    r.n = (m * vec4f(c.n, 0)).xyz;
    r.uv = c.uv;
    r.p = vec4f(r.w, 1) * q.vp;
    return r;
}

@vertex fn vs(c: Corner) -> V {
    return corner(c);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    var t = vec4f(1);
    if (paint.uses.x > 0) {
        t = textureSample(t_color, s0, i.uv);
    }
    if (paint.uses.w == 1 && t.a - 0.33 < 0) {
        discard;
    }
    var n = normalize(i.n);
    let v = normalize(q.eye.xyz - i.w);
    let tint = paint.tint;
    if (paint.uses.y > 0) {
        let g = textureSample(t_nor, s0, i.uv).xy * 2 - 1;
        let dp1 = dpdx(i.w);
        let dp2 = dpdy(i.w);
        let d1 = dpdx(i.uv);
        let d2 = dpdy(i.uv);
        let a = cross(dp2, n);
        let b = cross(n, dp1);
        let T = a * d1.x + b * d2.x;
        let B = a * d1.y + b * d2.y;
        let k = max(dot(T, T), dot(B, B));
        if (k > 1e-14) {
            n = normalize(T * g.x / sqrt(k) + B * g.y / sqrt(k) + n * sqrt(saturate(1 - dot(g, g))));
        }
    }
    var m = vec3f(0, 0.55, 0.5);
    if (paint.uses.z > 0) {
        m = textureSample(t_mra, s0, i.uv).rgb;
    }
    let color = t.rgb * tint.rgb;
    var aem = vec3f(1, 0, 0);
    if (tint.a > 0) {
        aem = textureSample(t_aem, s0, i.uv).rgb;
    }
    let shines = t.rgb * aem.g * 2 + select(vec3f(0), tint.rgb * 1.5, tint.a < 0);
    return lit(color, m, n, v, aem.r, shines, paint.uses.z > 1);
}

/// `m`: how metallic, how rough and how much it mirrors. `open`: how much light comes into its creases. `own`: it says how much it mirrors.
fn lit(color: vec3f, m: vec3f, n: vec3f, v: vec3f, open: f32, shines: vec3f, own: bool) -> vec4f {
    let sun = q.sun;
    let light = q.light;
    let H = normalize(sun.xyz + v);
    let a2 = pow(clamp(m.g, 0.15, 1), 4);
    let nh = saturate(dot(n, H));
    let D = a2 / (3.14159 * pow(nh * nh * (a2 - 1) + 1, 2));
    let F0 = mix(vec3f(select(0.04, 0.08 * m.b, own)), color, m.r);
    let sky = mix(vec3f(0.42, 0.36, 0.32), vec3f(0.62, 0.68, 0.82), n.z * 0.5 + 0.5);
    let solar = vec3f(1, 0.72, 0.42) * saturate(dot(n, sun.xyz)) * sun.w * light.x * 1.6;
    let bounce = reflect(-v, n);
    let amb = mix(vec3f(0.20, 0.17, 0.15), vec3f(0.75, 0.85, 1.05), smoothstep(-0.35, 0.55, bounce.z));
    let fr = pow(1 - saturate(dot(n, v)), 5) * (1 - m.g);
    let c = color * (1 - m.r) * (sky * light.y * 1.1 * open + solar) + F0 * min(D, 8) * 0.25 * solar
        + (F0 * 0.65 + (1 - F0) * fr * 0.25) * mix(sky, amb, 1 - m.g) * light.y * open + shines;
    return vec4f(c * 1.1, 1);
}

fn square(v: u32) -> vec2f {
    return vec2f(f32(v == 1 || v == 2 || v == 4), f32(v == 2 || v == 4 || v == 5)) * 2 - 1;
}

struct Mark {
    @builtin(position) p: vec4f,
    @location(0) q: vec2f,
}

@vertex fn vs_mark(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Mark {
    // shot mark: a 5 uu square resting on the surface
    let n = q.mark[i * 2 + 1].xyz;
    let a = normalize(cross(n, select(vec3f(1, 0, 0), vec3f(0, 0, 1), abs(n.z) < 0.9)));
    let b = cross(n, a);
    let c = square(v);
    var o: Mark;
    o.q = c;
    o.p = vec4f(q.mark[i * 2].xyz + n * 0.6 + (a * c.x + b * c.y) * 2.5, 1) * q.vp;
    return o;
}

@fragment fn ps_mark(i: Mark) -> @location(0) vec4f {
    return vec4f(0.02, 0.018, 0.016, saturate((1 - length(i.q)) * 3) * 0.9);
}

struct Flash {
    @builtin(position) p: vec4f,
    @location(0) q: vec2f,
    @location(1) f: f32,
}

@vertex fn vs_flash(@builtin(vertex_index) v: u32) -> Flash {
    // flash: a square facing the camera, drawn by us
    let c = square(v);
    let s = sin(q.mark[1].x);
    let k = cos(q.mark[1].x);
    var o: Flash;
    o.q = vec2f(c.x * k - c.y * s, c.x * s + c.y * k);
    o.f = q.mark[1].y;
    let p = vec4f(q.mark[0].xyz, 1) * q.vp;
    o.p = vec4f(p.xy + c * vec2f(q.mark[1].w, 1) * q.mark[0].w * p.w, p.zw);
    return o;
}

@fragment fn ps_flash(i: Flash) -> @location(0) vec4f {
    let r = length(i.q);
    let a = atan2(i.q.y, i.q.x);
    let p = pow(abs(cos(a * 2.5)), 6) * 0.7 + 0.3;
    let b = saturate(1 - r / p);
    let n = saturate(1 - r * 3);
    return vec4f((vec3f(1, 0.55, 0.18) * b * b * 1.4 + vec3f(1, 0.9, 0.7) * n) * i.f, 1);
}

// Enemy highlight. The curve is a reference measurement.
// a hair in front, so it does not fight with the body
@vertex fn vs_highlight(c: Corner) -> V {
    var r = corner(c);
    r.p.z *= 1.0004;
    return r;
}

fn falloff(u: f32) -> f32 {
    // 1 at the edge; falls between points 15 and 26 of a 32 entry table
    var t = array<f32, 14>(1, 0.980, 0.875, 0.765, 0.659, 0.553, 0.447, 0.341, 0.235, 0.125, 0.020, 0, 0, 0);
    let x = clamp(saturate(u) * 32 - 0.5 - 15, 0, 12);
    let i = i32(x);
    return mix(t[i], t[i + 1], x - f32(i));
}

@fragment fn ps_highlight(i: V) -> @location(0) vec4f {
    let n = normalize(i.n);
    let d = q.eye.xyz - i.w;
    let far = length(d) / 100;
    let distant = q.mark[1].y * smoothstep(5, 30, far);
    let edge = min(1, abs(dot(n, d / (far * 100))) * 1.25 / q.mark[1].x);
    var a = falloff(0.3 + 0.8 * edge - 0.15 * distant - 0.05 * max(n.z, 0)) * (1 + 0.6 * distant);
    a *= mix(0.25, 1, smoothstep(-0.95, -0.35, n.z)) * mix(0.5, 1, smoothstep(0.14, 0.56, (i.w.z - q.mark[1].z) / 180));
    a = saturate(a) * q.mark[0].w;
    return vec4f(q.mark[0].rgb * a, a);
}
