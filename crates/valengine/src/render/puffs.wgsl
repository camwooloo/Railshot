struct Puff {
    // from the eye to the middle of the image and to its edges, 1 cm ahead
    ahead: vec4f, right: vec4f, up: vec4f,
    // from the eye; w: radius
    center: vec4f,
    color: vec4f,
    // towards the sun; w: how it is drawn
    sun: vec4f,
    // light of the air; w: seconds
    air: vec4f,
    // the part of the image it can be on
    box: vec4f,
    // how hot, how dense, how near the nearest thing can be
    how: vec4f,
}
struct V { @builtin(position) p: vec4f, @location(0) at: vec2f }

@group(0) @binding(0) var<uniform> q: Puff;
@group(1) @binding(0) var t_depth: texture_depth_2d;

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let at = mix(q.box.xy, q.box.zw, vec2f(f32(i & 1), f32(i >> 1)));
    return V(vec4f(at, 0., 1.), at);
}

fn luck(p: vec3f) -> f32 {
    let a = fract(p * vec3f(.1031, .1030, .0973));
    let b = a + dot(a, a.yxz + 33.33);
    return fract((b.x + b.y) * b.z);
}
fn noise(p: vec3f) -> f32 {
    let c = floor(p);
    let f = p - c;
    let k = f * f * (3. - 2. * f);
    let low = mix(mix(luck(c), luck(c + vec3f(1., 0., 0.)), k.x), mix(luck(c + vec3f(0., 1., 0.)), luck(c + vec3f(1., 1., 0.)), k.x), k.y);
    let top = mix(mix(luck(c + vec3f(0., 0., 1.)), luck(c + vec3f(1., 0., 1.)), k.x), mix(luck(c + vec3f(0., 1., 1.)), luck(c + vec3f(1., 1., 1.)), k.x), k.y);
    return mix(low, top, k.z);
}
// `p`: in radii. How much of it is there.
fn cloud(p: vec3f) -> f32 {
    let move_up = vec3f(0., 0., q.air.w * .22);
    let way = normalize(p + 1e-5);
    let big = noise(way * 2.6 + move_up + 7.);
    let small = noise(p * 6.5 + move_up * 1.7);
    let edge = .80 + .17 * big + .09 * (small - .5);
    return smoothstep(edge, edge - .07, length(p));
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let way = q.ahead.xyz + q.right.xyz * i.at.x + q.up.xyz * i.at.y;
    let slant = length(way);
    let d = way / slant;
    let r = q.center.w;
    let o = -q.center.xyz / r;
    let b = dot(o, d);
    let h = b * b - dot(o, o) + 1.;
    if h <= 0. { discard; }
    let z = textureLoad(t_depth, vec2i(i.p.xy), 0);
    let wall = slant * q.how.z / max(z, 1e-7) / r;
    let begins = max(-b - sqrt(h), 0.);
    let ends = min(-b + sqrt(h), wall);
    if ends <= begins { discard; }
    let kind = i32(q.sun.w);
    if kind == 1 {  // light
        let much = pow((ends - begins) * .5, 2.5) * q.color.a;
        return vec4f(q.color.rgb * much, much * q.how.y);
    }
    if kind == 2 {  // a thin shell
        let n = normalize(o + d * begins);
        let much = pow(1. - abs(dot(n, d)), 3.) * q.color.a * smoothstep(0., .2, wall - begins);
        return vec4f(q.color.rgb * much, 0.);
    }
    if kind == 3 {  // something solid
        let n = normalize(o + d * begins);
        let lit = .35 + .65 * max(dot(n, q.sun.xyz), 0.);
        let band = step(abs(n.z), .22);
        return vec4f(mix(vec3f(.05, .055, .06) * lit * 2., q.color.rgb, band), 1.);
    }
    const STEPS = 9;
    let whole = min(ends - begins, 1.3);
    let step_of = whole / f32(STEPS);
    var through = 1.;
    var sum = vec3f(0.);
    // another place in each point of the image, so that no layers are seen
    let start = luck(vec3f(i.p.xy, 3.));
    for (var k = 0; k < STEPS; k++) {
        let p = o + d * (begins + (f32(k) + start) * step_of);
        let c = cloud(p);
        if c <= .01 { continue; }
        let much = 1. - exp(-c * step_of * 15. * q.how.y);
        // the sun comes from one side, and folds are darker
        let n = normalize(p + 1e-5);
        let side = dot(n, q.sun.xyz);
        let folds = .38 + .8 * noise(p * 4.2 + vec3f(0., 0., q.air.w * .3)) * (.6 + .8 * noise(p * 9.5 + 5.));
        let light = (q.air.xyz * (.75 + .25 * n.z) + vec3f(1., .94, .84) * max(side * .8 + .3, 0.)) * folds;
        var color = q.color.rgb * light;
        let hot = clamp(q.how.x * 1.7 - noise(p * 3.1 + 11.) * 1.1, 0., 1.);
        color = mix(color, mix(vec3f(1.5, .2, .02), vec3f(3.2, 1.7, .5), hot) * hot * 1.3 + color * .2, min(hot * 3., 1.));
        sum += color * much * through;
        through *= 1. - much;
        if through < .02 { break; }
    }
    // in front of the eye there is always some of it
    let inside = smoothstep(1., .82, length(o));
    let fog = inside * (1. - exp(-(ends - begins) * 5.));
    sum += q.color.rgb * (q.air.xyz * .8 + .22) * fog * through;
    through *= 1. - fog;
    return vec4f(sum, 1. - through) * q.color.a;
}
