struct Glass { vp: mat4x4f, eye: vec4f, sun: vec4f, lo: vec4f, hi: vec4f }  // the last of lo: joints, of hi: milk

@group(0) @binding(0) var<uniform> q: Glass;
@group(1) @binding(0) var t_scene: texture_2d<f32>;
@group(1) @binding(1) var s: sampler;

struct V { @builtin(position) p: vec4f, @location(0) w: vec3f, @location(1) @interpolate(flat, either) n: vec3f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    var quad = array(vec2f(0, 0), vec2f(1, 0), vec2f(1, 1), vec2f(0, 0), vec2f(1, 1), vec2f(0, 1));
    let face = i / 6;
    let axis = face / 2;
    let side = f32(face % 2);
    let at = quad[i % 6];
    var k = vec3f(at, side);
    if axis == 0 { k = vec3f(side, at); }
    if axis == 1 { k = vec3f(at.x, side, at.y); }
    let w = mix(q.lo.xyz, q.hi.xyz, k);
    let n = vec3f(vec3u(0, 1, 2) == vec3u(axis)) * (side * 2 - 1);
    return V(vec4f(w, 1) * q.vp, w, n);
}

// How much of the pixel a line of this half width covers, d away from its middle; thin ones fade instead of flickering.
fn line_at(d: f32, width: f32, size: f32) -> f32 {
    let pixel = max(size, .001);
    return saturate((width - d) / pixel + .5) * saturate(width * 2 / pixel);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let n = i.n;
    let x = abs(n.x) > .5;
    let z = abs(n.z) > .5;
    let at = select(select(i.w.xz, i.w.yz, x), i.w.xy, z);
    let start = select(select(q.lo.xz, q.lo.yz, x), q.lo.xy, z);
    let end = select(select(q.hi.xz, q.hi.yz, x), q.hi.xy, z);
    let pixel = fwidth(at);
    let v = normalize(i.w - q.eye.xyz);
    let facing = -dot(v, n);
    if facing < 0 { discard; }
    let r = reflect(v, n);
    let seen = vec4f(r, 0) * q.vp;
    // what is out of the screen is not known: there it fades to the color of a cloudy sky
    let p = seen.xy / max(seen.w, .001);
    let known = select(0., 1 - smoothstep(.75, 1., max(abs(p.x), abs(p.y))), seen.w > .001);
    let there = textureSampleLevel(t_scene, s, clamp(p, vec2f(-1), vec2f(1)) * vec2f(.5, -.5) + .5, 0).rgb;
    let mirrored = mix(vec3f(.42, .38, .46), there, known);
    let shine = .05 + .75 * pow(1 - saturate(facing), 4.);
    var c = mirrored * shine;
    var a = shine;
    // the body of the glass: a little green and white
    let body = .07 + q.hi.w;
    c += vec3f(.55, .74, .76) * body * (1 - a);
    a += body * (1 - a);
    // where the sheets meet, and the polished edge
    let edge = min(at - start, end - at);
    var lines = max(line_at(edge.x, 4., pixel.x), line_at(edge.y, 4., pixel.y));
    if q.lo.w > 0 {
        let g = abs(fract((at - start) / q.lo.w + .5) - .5) * q.lo.w;
        lines = max(lines, .55 * max(line_at(g.x, 1.6, pixel.x), line_at(g.y, 1.6, pixel.y)));
    }
    lines *= .7;
    c = mix(c, vec3f(.92, .97, 1), lines);
    a = mix(a, 1., lines);
    c += pow(saturate(dot(r, q.sun.xyz)), 1400.) * vec3f(9, 7.5, 5.5);
    return vec4f(c, a);
}
