// Dust, splinters and sparks where something is hit. Every bit is a square whose way follows from its number and the time. Places are
// measured from the eye, in centimetres.
struct Numbers {
    vp: mat4x4f,  // line by line: the vector goes on the left
    right: vec4f,  // w: light on the dust
    up: vec4f,  // w: smallest width of a spark for each unit of distance
    sun: vec4f,
}

@group(0) @binding(0) var<uniform> q: Numbers;

struct Puff {
    @location(0) p: vec4f,  // w: how long ago
    @location(1) n: vec4f,  // w: what was hit
    @location(2) dir: vec4f,  // w: which one, and how strong
}

struct V {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) how: vec4f,  // 0 dust, 1 splinter, 2 spark, 3 flash; where its noise is; how much of it is gone
    @location(3) above: f32,  // over the surface, in its own sizes
}

// As many of each: 14 of dust, 14 splinters, 17 sparks and a flash.
const DUST = 14u;
const CHIPS = 28u;
const SPARKS = 45u;

struct Kind {
    dust: vec4f,  // color, and how dense
    chip: vec4f,  // color, and how many
    spark: vec4f,  // color, and how many
    size: vec4f,  // of the dust, how long it lasts, how fast sparks fly, strength of the flash
}

const KINDS = array<Kind, 8>(
    // stone
    Kind(vec4f(.80, .74, .65, .50), vec4f(.50, .46, .41, .75), vec4f(1., .62, .25, .22), vec4f(1., .80, 620., .30)),
    // metal
    Kind(vec4f(.55, .57, .60, .16), vec4f(.30, .30, .31, .0), vec4f(1., .66, .28, 1.), vec4f(.7, .45, 1050., 1.)),
    // wood
    Kind(vec4f(.56, .44, .31, .42), vec4f(.62, .42, .23, 1.), vec4f(1., .6, .3, .0), vec4f(.8, .75, 500., .0)),
    // earth
    Kind(vec4f(.33, .275, .21, .62), vec4f(.22, .16, .10, 1.), vec4f(1., .6, .3, .0), vec4f(1.15, .95, 500., .0)),
    // body of a bot, head, and the last hit
    Kind(vec4f(.60, .62, .66, .10), vec4f(.25, .26, .29, .25), vec4f(1., .70, .34, .6), vec4f(.6, .35, 800., .7)),
    Kind(vec4f(.70, .74, .80, .16), vec4f(.28, .29, .33, .6), vec4f(1., .86, .58, 1.), vec4f(.8, .40, 1150., 1.5)),
    Kind(vec4f(.55, .57, .62, .30), vec4f(.25, .26, .30, 1.), vec4f(1., .74, .38, 1.), vec4f(1.2, .7, 1250., 1.7)),
    // a blade that scratches
    Kind(vec4f(.75, .70, .62, .22), vec4f(.50, .46, .41, .35), vec4f(1., .72, .36, .7), vec4f(.6, .45, 700., .4)),
);

const SQUARE = array<vec2f, 6>(vec2f(-1, -1), vec2f(1, -1), vec2f(1, 1), vec2f(-1, -1), vec2f(1, 1), vec2f(-1, 1));

fn luck(seed: f32, k: f32) -> vec4f {
    var p = fract(vec4f(seed, k, seed + k, seed * .37 + k * 1.7) * vec4f(.1031, .1030, .0973, .1099));
    p += dot(p, p.wzxy + 33.33);
    return fract((p.xxyz + p.yzzw) * p.zywx);
}

@vertex fn vs(a: Puff, @builtin(vertex_index) i: u32) -> V {
    var kinds = KINDS;
    var square = SQUARE;
    let kind = kinds[u32(a.n.w + .5)];
    let bit = i / 6u;
    let c = square[i % 6u];
    let seed = floor(a.dir.w);
    let strength = mix(.55, 1., fract(a.dir.w));
    let r = luck(seed + 1., f32(bit) + 1.);
    let r2 = luck(seed + 71., f32(bit) + 31.);
    let n = a.n.xyz;
    let side = normalize(cross(n, select(vec3f(0, 0, 1), vec3f(1, 0, 0), abs(n.z) > .9)));
    let other = cross(n, side);
    // sparks and splinters leave as light does from a mirror, dust straight away from the wall
    let back = normalize(mix(n, reflect(a.dir.xyz, n), .45) + n * .2);
    let round = r.x * 6.2832;
    let around = side * cos(round) + other * sin(round);
    let t = a.p.w;
    var o: V;
    o.at = vec4f(0, 0, -1, 1);
    o.uv = c;
    o.above = 9.;

    if bit < DUST {
        // a few bits fly out in a thin jet, the others lie around the hole and grow
        let jet = f32(bit < 5u);
        let life = kind.size.y * mix(.55, 1., r.y) * mix(1., .75, jet);
        let u = t / life;
        if u >= 1. || kind.dust.w <= 0. { return o; }
        let drag = 1. - exp(-t * 7.);
        let way = n * mix(mix(7., 20., r.z), mix(26., 84., r.z), jet) + around * mix(mix(7., 26., r.w), mix(1., 9., r.w), jet);
        let size = kind.size.x * strength * mix(mix(4., 9., jet), mix(13., 25., r2.x), drag) * (1. + u * .5);
        let p = a.p.xyz + n * 1.5 + way * drag * strength + vec3f(0, 0, 1) * (t * 9. - t * t * 7. * jet);
        let turn = r2.y * 6.2832 + t * (r2.z - .5) * 1.2;
        let d = vec2f(c.x * cos(turn) - c.y * sin(turn), c.x * sin(turn) + c.y * cos(turn));
        let w = p + (q.right.xyz * d.x + q.up.xyz * d.y) * size;
        // near the eye it would cover the view
        let clear = smoothstep(40., 160., length(p));
        let round3 = normalize(q.right.xyz * d.x + q.up.xyz * d.y + cross(q.right.xyz, q.up.xyz) * .6);
        let lit = .62 + .38 * clamp(dot(round3, q.sun.xyz) * .5 + .5, 0., 1.) + .1 * round3.z;
        o.at = vec4f(w, 1) * q.vp;
        o.color = vec4f(kind.dust.xyz * lit * q.right.w * mix(.92, 1.08, r2.w), kind.dust.w * strength * clear * min(t / .025, 1.) * pow(1. - u, 1.4));
        o.how = vec4f(0, r2.xy * 17., u);
        o.above = dot(w - a.p.xyz, n) / (size * .55);
        return o;
    }
    if bit < CHIPS {
        let k = f32(bit - DUST) / f32(CHIPS - DUST);
        let life = mix(.35, .85, r.y);
        if t > life || k >= kind.chip.w * strength { return o; }
        let drag = (1. - exp(-t * 2.2)) / 2.2;
        let v = back * mix(90., 330., r.z * r.z) + around * mix(20., 130., r.w) + vec3f(0, 0, 60. * r2.x);
        let p = a.p.xyz + n + v * drag - vec3f(0, 0, 1) * 430. * t * t;
        // wood splits into long pieces
        let wood = f32(u32(a.n.w + .5) == 2u);
        let earth = f32(u32(a.n.w + .5) == 3u);
        let size = mix(.35, 1.15 + earth, r2.y * r2.y) * (1. - smoothstep(.75, 1., t / life));
        let turn = r2.z * 6.2832 + t * (r2.w - .5) * 44.;
        let flip = mix(.35, 1., abs(cos(t * 21. * r.w + r.x * 6.)));
        let s = vec2f(c.x * mix(1., 3.2, wood), c.y * mix(flip, flip * .45, wood)) * size;
        let d = vec2f(s.x * cos(turn) - s.y * sin(turn), s.x * sin(turn) + s.y * cos(turn));
        o.at = vec4f(p + q.right.xyz * d.x + q.up.xyz * d.y, 1) * q.vp;
        o.color = vec4f(kind.chip.xyz * mix(.55, 1.15, flip) * mix(.75, 1.2, r2.x) * q.right.w, 1.);
        o.how = vec4f(1, r.zw, 0);
        return o;
    }
    if bit < SPARKS {
        let k = f32(bit - CHIPS) / f32(SPARKS - CHIPS);
        let life = mix(.10, .42, r.y * r.y);
        if t > life || k >= kind.spark.w { return o; }
        let v = normalize(back * mix(.5, 1.5, r.z) + around * mix(.15, 1.1, r.w)) * kind.size.z * mix(.25, 1., r2.x) * strength;
        let fall = vec3f(0, 0, 1) * 490.;
        let t0 = max(t - .026, 0.);
        let head = a.p.xyz + n + v * (1. - exp(-t * 5.)) / 5. - fall * t * t;
        let tail = a.p.xyz + n + v * (1. - exp(-t0 * 5.)) / 5. - fall * t0 * t0;
        let far = length(head);
        let wide = max(.3, far * q.up.w);
        let along = head - tail + normalize(v) * wide;
        let across = normalize(cross(along, head) + vec3f(1e-5, 0, 0)) * wide;
        let p = mix(tail, head, c.x * .5 + .5) + across * c.y + normalize(along) * c.x * wide;
        let left = 1. - t / life;
        o.at = vec4f(p, 1) * q.vp;
        // from white to the color of what glows, as it cools
        let hot = mix(kind.spark.xyz * vec3f(1., .55, .35), mix(kind.spark.xyz, vec3f(1.), .3), left * left);
        o.color = vec4f(hot * 7. * (.25 + .75 * left) * min(1., .22 / wide + .35), 0.);
        o.how = vec4f(2, r.zw, 0);
        return o;
    }
    let life = .055;
    if t > life || kind.size.w <= 0. { return o; }
    let size = mix(7., 11., r.x) * (.6 + t / life * .6) * strength;
    let p = a.p.xyz + n * 3.;
    let turn = r.y * 6.2832;
    let d = vec2f(c.x * cos(turn) - c.y * sin(turn), c.x * sin(turn) + c.y * cos(turn)) * size;
    o.at = vec4f(p + q.right.xyz * d.x + q.up.xyz * d.y, 1) * q.vp;
    o.color = vec4f(mix(kind.spark.xyz, vec3f(1.), .35) * kind.size.w * 4. * (1. - t / life), 0.);
    o.how = vec4f(3, r.zw, 0);
    return o;
}

fn grain(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3. - 2. * f);
    let a = luck(i.x + 7., i.y + 3.).x;
    let b = luck(i.x + 8., i.y + 3.).x;
    let c = luck(i.x + 7., i.y + 4.).x;
    let d = luck(i.x + 8., i.y + 4.).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let r = length(i.uv);
    if i.how.x < .5 {
        // what is left of it breaks up from the edge
        let g = grain(i.uv * 1.9 + i.how.yz) * .62 + grain(i.uv * 4.7 + i.how.zy) * .38;
        let body = smoothstep(1., .15, r + (g - .5) * .75);
        let a = i.color.w * body * smoothstep(i.how.w * .75 - .25, i.how.w * .75 + .3, g) * clamp(i.above, 0., 1.);
        if a < .003 { discard; }
        return vec4f(i.color.xyz * a * (.86 + .28 * g), a);
    }
    if i.how.x < 1.5 {
        // no two splinters have the same corners
        if i.uv.x * (i.how.y - .5) + i.uv.y > .55 || i.uv.y * (i.how.z - .5) * 1.5 - i.uv.x > .8 { discard; }
        return vec4f(i.color.xyz, 1.);
    }
    if i.how.x < 2.5 {
        let edge = clamp(1. - i.uv.y * i.uv.y, 0., 1.);
        return vec4f(i.color.xyz * edge * smoothstep(-1.1, .5, i.uv.x), 0.);
    }
    let star = pow(abs(cos(atan2(i.uv.y, i.uv.x) * 2.5)), 8.) * .75 + .25;
    let b = clamp(1. - r / star, 0., 1.);
    return vec4f(i.color.xyz * (b * b + clamp(1. - r * 3.5, 0., 1.)), 0.);
}
