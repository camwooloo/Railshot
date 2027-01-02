// The open place of the rhythm mode. The sky is painted once; the rest comes from formulas in every frame. Colors are in linear light.
struct Ball {
    at: vec4f,    // center, radius
    look: vec4f,  // hold, opacity, timing ring (1 far, 0 closed, negative: none), how much of the hold is left
    now: vec4f,   // being held, covered by shots, seconds since it broke (negative: whole), missed
}

// w of eye, ahead, right and up: time, exposure, face of the sky being painted, where the orbs are
struct Space {
    vp: mat4x4f,
    eye: vec4f,
    ahead: vec4f,
    right: vec4f,
    up: vec4f,
    area: vec4f,               // where the player walks: smallest x and y, largest x and y
    balls: array<Ball, 24>,
    music: array<vec4f, 8>,    // strength of each range of the sound now, from bass to treble
}

@group(0) @binding(0) var<uniform> c: Space;
@group(1) @binding(0) var t_sky: texture_cube<f32>;
@group(1) @binding(1) var s_sky: sampler;
@group(0) @binding(0) var t_flat: texture_2d<f32>;

// either edge may be the larger one
fn step_of(a: f32, b: f32, x: f32) -> f32 {
    let t = saturate((x - a) / (b - a));
    return t * t * (3 - 2 * t);
}

fn hash1(n: f32) -> f32 { return fract(sin(n * 91.3458) * 47453.5453); }
fn hash3(at: vec3f) -> f32 {
    var p = fract(at * .1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}
fn hash2(p: vec2f) -> vec2f {
    var q = fract(p.xyx * vec3f(.1031, .1030, .0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}
fn noise(p: vec3f) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3 - 2 * f);
    let a = vec4f(hash3(i), hash3(i + vec3f(1, 0, 0)), hash3(i + vec3f(0, 1, 0)), hash3(i + vec3f(1, 1, 0)));
    let b = vec4f(hash3(i + vec3f(0, 0, 1)), hash3(i + vec3f(1, 0, 1)), hash3(i + vec3f(0, 1, 1)), hash3(i + 1));
    let m = mix(a, b, f.z);
    let n = mix(m.xz, m.yw, f.x);
    return mix(n.x, n.y, f.y);
}
fn fbm(at: vec3f) -> f32 {
    var p = at;
    var s = 0.;
    var w = .5;
    for (var k = 0; k < 6; k++) {
        s += noise(p) * w;
        p = p.yzx * 2.03 + 7.1;
        w *= .5;
    }
    return s;
}

// The work image has few bits: without this grain the dark gradients come out in bands.
fn finish(color: vec3f, a: f32, pixel: vec2f) -> vec4f {
    let g = fract(52.9829189 * fract(dot(pixel, vec2f(.06711056, .00583715)))) - .5;
    return vec4f(max(color, vec3f(0)) * (1 + g * vec3f(.03, .03, .06)) / max(c.ahead.w, .05), a);
}

struct S { @builtin(position) p: vec4f, @location(0) q: vec2f }

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> S {
    let q = vec2f(f32(i << 1 & 2), f32(i & 2)) * 2 - 1;
    return S(vec4f(q, 0, 1), q);
}

// The sky is painted once, on the six faces of a cube.
@fragment fn ps_paint(i: S) -> @location(0) vec4f {
    let u = i.q.x;
    let v = -i.q.y;
    var d: vec3f;
    switch i32(c.right.w + .5) {
        case 0: { d = vec3f(1, -v, -u); }
        case 1: { d = vec3f(-1, -v, u); }
        case 2: { d = vec3f(u, 1, v); }
        case 3: { d = vec3f(u, -1, -v); }
        case 4: { d = vec3f(u, -v, 1); }
        default: { d = vec3f(-u, -v, -1); }
    }
    d = normalize(d);
    let h = d.z;
    let warp = fbm(d * 1.9 + 3.7);
    let clouds = fbm(d * 2.3 + warp * 1.6);
    let fine = fbm(d * 6 + warp * 2.2 + 11);
    var o = mix(vec3f(.017, .007, .058), vec3f(.006, .004, .026), saturate(h * 1.4));
    o += pow(saturate(clouds * 2.1 - .85), 2.) * vec3f(.11, .030, .27);
    o += pow(saturate(fbm(d * 2.9 + 23 - warp) * 2.2 - 1), 2.) * vec3f(.22, .025, .17);
    // the galaxy crosses the sky ahead
    let t = dot(d, normalize(vec3f(-.465, -.4725, .5925))) + (warp - .5) * .22;
    let dust = step_of(.36, .62, fine);
    o += exp(-t * t * 20) * vec3f(.045, .018, .12) * (.4 + 1.2 * clouds);
    o += exp(-t * t * 95) * dust * vec3f(.17, .08, .29);
    o += exp(-t * t * 420) * dust * dust * vec3f(.16, .10, .17);
    // light on the horizon, over a sea of mist
    let streak = fbm(vec3f(d.xy / max(length(d.xy), .05) * 2.4, h * 13) + 5);
    let l = vec2f(h - .015 - (warp - .5) * .10, h + .075 + (streak - .5) * .10);
    o += exp(-abs(l.x) * select(14., 9., l.x > 0)) * vec3f(.045, .15, .52) * (.35 + 1.1 * streak);
    o += exp(-l.y * l.y * 420) * vec3f(.42, .07, .46) * step_of(.3, .7, streak);
    if h < 0 { o = mix(o, vec3f(.035, .010, .085) * (.5 + clouds), saturate(-h * 2.6)); }
    return vec4f(o * .8, 1);
}

fn stars(d: vec3f, cells: f32, seed: f32) -> vec3f {
    let a = abs(d);
    var g = d.xy / d.z;
    var side = 6 + sign(d.z);
    if a.x > a.y && a.x > a.z {
        g = d.yz / d.x;
        side = sign(d.x);
    } else if a.y > a.z {
        g = d.xz / d.y;
        side = 3 + sign(d.y);
    }
    g *= cells;
    let cell = floor(g);
    let r = hash2(cell + seed + side * 37);
    let at = hash2(cell * 1.7 + seed * 3.1 + side * 11);
    if r.x < .80 { return vec3f(0); }
    let far = length(g - cell - .15 - .7 * at);
    let size = .035 + .045 * r.y * r.y;
    var shine = pow((r.x - .80) / .20, 4.) * 1.8 + .10;
    shine *= .8 + .2 * sin(c.eye.w * (1 + 2 * r.y) + r.x * 90);
    return step_of(size * 1.9, size * .3, far) * shine * mix(vec3f(.62, .72, 1), vec3f(1, .80, .95), at.x);
}

fn sky(d: vec3f) -> vec3f { return textureSampleLevel(t_sky, s_sky, d, 0).rgb; }

@fragment fn ps_sky(i: S) -> @location(0) vec4f {
    let d = normalize(c.ahead.xyz + c.right.xyz * i.q.x + c.up.xyz * i.q.y);
    let o = sky(d) + (stars(d, 34, 1) + stars(d, 62, 7) * .6) * step_of(-.02, .2, d.z);
    return finish(o, 1, i.p.xy);
}

struct W {
    @builtin(position) p: vec4f,
    @location(0) w: vec3f,
    @location(1) @interpolate(flat) n: f32,
}

fn corner(i: u32) -> vec2f {
    var quad = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(1, 1), vec2f(0, 0), vec2f(1, 1), vec2f(0, 1));
    return quad[i];
}

@vertex fn vs_floor(@builtin(vertex_index) i: u32) -> W {
    let w = vec3f(mix(c.area.xy, vec2f(c.up.w, c.area.w), corner(i)), 0);
    return W(vec4f(w, 1) * c.vp, w, 0);
}

fn sound_at(band: i32) -> f32 { return c.music[band / 4][band % 4]; }

// Equalizer over the line where the space meets the mist, as far as the sky: bass ahead, treble to the sides.
struct E {
    @builtin(position) p: vec4f,
    @location(0) q: vec3f,                      // across the bar, along it, height of the bar
    @location(1) @interpolate(flat) n: vec2f,   // mirrored under the horizon, distance from the middle
}
@vertex fn vs_music(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> E {
    let q = corner(i % 6);
    let mirrored = i >= 6;
    let j = f32(k / 2);
    let along = j / 109;
    let f = along * 31;
    let level = mix(sound_at(i32(f)), sound_at(min(i32(f) + 1, 31)), fract(f));
    let height = .006 + .20 * level * (1 - .35 * along);
    let angle = (j + .5 + (q.x - .5) * .42) * .0150 * select(-1., 1., k % 2 == 1);
    let d = vec3f(cos(angle), sin(angle), -.05 + select(1., -.42, mirrored) * height * q.y);
    return E(vec4f(c.eye.xyz + d * 4000, 1) * c.vp, vec3f(q, height), vec2f(select(0., 1., mirrored), along));
}
@fragment fn ps_music(i: E) -> @location(0) vec4f {
    // the whole gradient fits in each bar: born from the mist in magenta, through violet, to a light blue tip
    let t = i.q.y;
    let tall = saturate(i.q.z / .16);
    var o = mix(vec3f(.95, .06, .55), vec3f(.30, .10, 1.25), step_of(.05, .55, t));
    o = mix(o, vec3f(.10, .85, 2), step_of(.45, 1, t) * (.35 + .65 * tall));
    var a = mix(.05, .85, step_of(0, .9, t));
    if i.n.x > 0 {
        o = vec3f(.75, .07, .75);
        a = .22 * (1 - t) * (1 - t);
    }
    a *= 1 - step_of(.72, 1, i.n.y);
    return finish(o * a, a * .5, i.p.xy);
}

fn line_at(x: f32, width: f32) -> f32 { return exp(-abs(x) / width); }

fn plate(cell: vec2f) -> vec2f { return cell + .15 + .7 * hash2(cell); }

@fragment fn ps_floor(i: W) -> @location(0) vec4f {
    // broken into plates toward the end
    let g = i.w.xy / 105;
    let cell = floor(g);
    let wide = fwidth(i.w.xy / 40);
    var best = vec2f(0);
    var nearest = vec2f(0);
    var near = 9.;
    var edge = 9.;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let other = cell + vec2f(f32(x), f32(y));
        let d = plate(other) - g;
        if dot(d, d) < near {
            near = dot(d, d);
            best = other;
            nearest = d;
        }
    } }
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let other = cell + vec2f(f32(x), f32(y));
        let d = plate(other) - g;
        if any(other != best) { edge = min(edge, dot((nearest + d) * .5, normalize(d - nearest))); }
    } }
    let r = hash2(best + 9);
    let middle = (best.x + .15 + .7 * hash2(best).x) * 105;
    let broken = step_of(c.area.z + 10, c.up.w - 30, middle);
    if broken > .15 + .85 * r.x { discard; }
    var to = i.w - c.eye.xyz;
    let dist = length(to);
    to /= dist;
    let cracks = step_of(c.area.z - 60, c.area.z + 90, i.w.x);
    var o = vec3f(.0065, .0045, .016) * (.7 + .6 * r.y * cracks);
    // small tiles where the player walks
    let t = i.w.xy / 40;
    let e = abs(fract(t - .5) - .5) / max(wide, vec2f(1e-4));
    o += (1 - saturate(min(e.x, e.y))) * (1 - cracks) * vec3f(.030, .014, .075) * saturate(1.3 - dist / 900);
    o += sky(reflect(to, vec3f(0, 0, 1))) * (.10 + .75 * pow(1 - abs(to.z), 3.));
    let beat = .8 + .2 * sin(c.eye.w * 1.7 + r.x * 6) + .9 * max(sound_at(1), sound_at(3));
    o += cracks * beat * (line_at(edge, .012) * vec3f(1.1, .22, .95) + line_at(edge, .07) * vec3f(.16, .02, .22)) * (.35 + .65 * r.y);
    let rim = min(i.w.xy - c.area.xy, vec2f(1e4, c.area.w - i.w.y));
    let border = min(rim.x, rim.y);
    o += line_at(border, 2.2) * vec3f(1.3, .35, 1.5) + line_at(border, 16) * vec3f(.14, .03, .22);
    let front = i.w.x - c.area.z;
    o += line_at(front, 1.8) * vec3f(.35, .45, 1.4) + line_at(front, 13) * vec3f(.02, .04, .16);
    return finish(o, 1, i.p.xy);
}

// The two sides and the back. The front one also stops the player but is not drawn: nothing comes between them and the orbs.
@vertex fn vs_walls(@builtin(vertex_index) i: u32) -> W {
    let wall = i / 6;
    let q = corner(i % 6);
    let a = vec2f(c.area.x, select(c.area.y, c.area.w, wall == 1));
    let b = select(c.area.xw, vec2f(c.area.z, a.y), wall < 2);
    let w = vec3f(mix(a, b, q.x), q.y * 260);
    return W(vec4f(w, 1) * c.vp, w, f32(wall));
}

@fragment fn ps_walls(i: W) -> @location(0) vec4f {
    let t = vec2f(select(i.w.y, i.w.x, i.n < 1.5), i.w.z) / 40;
    let e = abs(fract(t - .5) - .5) / max(fwidth(t), vec2f(1e-4));
    let mesh = 1 - saturate(min(e.x, e.y));
    let high = 1 - i.w.z / 260;
    let close = exp(-length(i.w - c.eye.xyz) / 110);
    let a = high * (.13 + .55 * mesh) + close * (.08 + .45 * mesh) * high;
    return finish(mix(vec3f(.16, .05, .42), vec3f(.42, .22, 1.1), mesh) * a, a * .55, i.p.xy);
}

// Pieces of rock adrift: boxes with their corners out of place.
@vertex fn vs_rocks(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> W {
    var order = array<u32, 36>(0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7);
    let n = f32(k) * 7.13 + 1;
    let r = vec4f(hash1(n), hash1(n + 1.7), hash1(n + 3.1), hash1(n + 4.9));
    let o = order[i];
    let at = vec3f(select(-1., 1., (o & 3) == 1 || (o & 3) == 2), select(-1., 1., (o & 3) > 1), select(-1., 1., o > 3));
    let p = f32(o);
    var v = at * (.55 + .45 * vec3f(hash1(n + p), hash1(n + p * 2.3 + 5), hash1(n + p * 3.7 + 9)));
    if o > 3 { v = v * vec3f(1.25, 1.25, 1); }
    let far = 1200 + 3000 * r.y;
    let size = mix(28., 150., r.z * r.z) * (.6 + far / 2600);
    v *= size * vec3f(1, .8, .32);
    let turn = r.w * 6.28 + c.eye.w * (.02 + .05 * r.x) * select(-1., 1., r.z > .5);
    let lean = (r.x - .5) * .5;
    let s = sin(turn);
    let co = cos(turn);
    v = vec3f(v.x * co - v.y * s, v.x * s + v.y * co, v.z);
    v.z += v.x * lean;
    // most of them ahead, where the player looks
    let angle = (r.x - .5) * select(6.28, 2.6, k % 4 != 0);
    let w = v + vec3f(cos(angle) * far, sin(angle) * far, -far * .035 - 330 * r.w * r.w + 60 * (r.z - .3)
        + 14 * sin(c.eye.w * .35 + r.y * 40));
    return W(vec4f(w, 1) * c.vp, w, r.w);
}

@fragment fn ps_rocks(i: W) -> @location(0) vec4f {
    var n = normalize(cross(dpdx(i.w), dpdy(i.w)));
    var to = i.w - c.eye.xyz;
    let dist = length(to);
    to /= dist;
    if dot(n, to) > 0 { n = -n; }
    var o = vec3f(.010, .007, .026) + saturate(n.z) * vec3f(.030, .026, .095) + saturate(-n.z) * vec3f(.09, .012, .10)
        + pow(1 - abs(dot(n, to)), 2.) * vec3f(.05, .06, .22);
    o *= .75 + .5 * noise(i.w * .03);
    return finish(mix(o, sky(to), 1 - exp(-dist / 5200)), 1, i.p.xy);
}

struct B {
    @builtin(position) p: vec4f,
    @location(0) q: vec2f,                     // from the center of the ball, in radiuses
    @location(1) @interpolate(flat) k: u32,
}

struct Basis { s: vec3f, r: vec3f, u: vec3f }
fn basis(center: vec3f) -> Basis {
    let s = normalize(center - c.eye.xyz);
    let r = normalize(cross(vec3f(0, 0, 1), s));
    return Basis(s, r, cross(s, r));
}

@vertex fn vs_balls(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> B {
    let b = c.balls[k];
    let a = basis(b.at.xyz);
    let q = (corner(i) * 2 - 1) * select(2.8, 3.4, b.now.z >= 0);
    return B(vec4f(b.at.xyz + (a.r * q.x + a.u * q.y) * b.at.w, 1) * c.vp, q, k);
}

fn stroke(d: f32, radius: f32, width: f32, aa: f32) -> f32 { return 1 - step_of(width - aa, width + aa, abs(d - radius)); }

// How far outside of the mark of an orb, a cut gem.
fn gem(t: vec2f) -> f32 {
    let m = abs(t);
    return max(m.x * .866 + m.y * .5, m.y) - .42;
}

@fragment fn ps_balls(i: B) -> @location(0) vec4f {
    let b = c.balls[i.k];
    let d = length(i.q);
    let aa = max(fwidth(d), 1e-4);
    let t = vec2f(i.q.x * .966 - i.q.y * .259, i.q.x * .259 + i.q.y * .966);
    let shape = gem(t);
    let e = max(fwidth(shape), 1e-4);
    let opacity = b.look.y;
    let hold = b.look.x > 0;
    let deep = select(vec3f(.50, .075, .002), vec3f(.004, .06, .42), hold);
    let mid = select(vec3f(1.25, .33, .012), vec3f(.02, .34, 1.25), hold);
    let hot = select(vec3f(2.3, 1.45, .32), vec3f(.95, 1.9, 2.3), hold);
    if b.now.z >= 0 {
        // broken: a flash and a wave; the pieces are drawn apart
        let t = b.now.z;
        let wave = 1 + 1.9 * (1 - exp(-t * 7));
        let left = saturate(1 - t / .5);
        var o = hot * exp(-t * 16) * exp(-d * d * 1.1) * 1.6 + mid * exp(-t * 9) * exp(-d * 1.3) * .8;
        o += mix(mid, hot, .4) * stroke(d, wave, .05 * left, aa) * left * left;
        return finish(o * step_of(3.4, 2.6, d), 0, i.p.xy);
    }
    var o = vec3f(0);
    var a = 0.;
    let held = b.now.x > 0;
    let covered = b.now.y > 0;
    let inside = 1 - step_of(1 - aa, 1 + aa, d);
    if inside > 0 {
        let z = sqrt(saturate(1 - d * d));
        let f = basis(b.at.xyz);
        let n = f.r * i.q.x + f.u * i.q.y - f.s * z;
        // round shading, from a dark side to a lit one, with few and clean colors
        let sun_at = normalize(vec3f(-.50, -.55, .72));
        let sun = dot(n, sun_at);
        o = mix(deep * .13, deep, step_of(-.60, .22, sun));
        o = mix(o, mid, step_of(.02, .86, sun));
        // light gathered on the far side of the glass, opposite to the sun
        o += mid * .55 * pow(saturate(dot(n, normalize(vec3f(-.35, .45, -.75)))), 2.);
        // the mark of the orb: a flat cut gem, always facing the player
        o = mix(o, mid * 1.15, .65 * (1 - step_of(0, .22, shape)));
        o = mix(o, hot * select(.74, 1., t.x * .5 + t.y * .866 > 0), 1 - step_of(-e, e, shape));
        // the edge turns away into shadow, with light coming back from behind and a reflection of the sun
        o *= mix(.38, 1, step_of(0, .55, z));
        let behind = saturate(dot(n, normalize(vec3f(.35, .62, -.55))));
        let edge = pow(1 - z, 2.2);
        o += edge * behind * mix(mid, vec3f(1.5, .35, 1.5), .45) * 1.5;
        let shine = dot(n, normalize(sun_at - f.s));
        o += hot * (.85 * step_of(.978, .990, shine) + .22 * pow(saturate(shine), 14.));
        if held && covered { o *= 1.35 + .25 * sin(c.eye.w * 40); }
        a = inside;
        o *= a;
    }
    let out = 1 - inside;
    let beyond = max(d - 1, 0);
    a += out * .45 * exp(-beyond * 7);
    o += out * mid * (.26 * exp(-beyond * 5) + .10 * exp(-beyond * 1.8)) * step_of(2.8, 2.0, d);
    if hold {
        // the aura empties clockwise as the hold goes by
        let turn = fract(atan2(i.q.x, i.q.y) / 6.2831853 + 1);
        let left = b.look.w;
        let full = select(step_of(0, .006, left - turn), 1., left >= .999);
        let tint = select(vec3f(.10, .85, 1.9), vec3f(1.6, .22, .16), held && !covered);
        let tick = step_of(.62, .42, abs(fract(turn * 64) - .5) * 2);
        o += tint * tick * stroke(d, 1.22, .055, aa) * (.10 + .55 * full);
        let arc = stroke(d, 1.38, .045, aa);
        o = o * (1 - arc * .5) + arc * (tint * .10 + full * mix(tint, vec3f(1.6), .35) * select(.8, 1.3, held));
        a = max(a, arc * (.3 + .6 * full));
        o += tint * full * .22 * exp(-abs(d - 1.38) * 9);
        o += tint * .25 * stroke(d, 1.52, .012, aa);
    }
    if b.look.z >= 0 {
        let radius = 1.03 + 1.6 * b.look.z;
        let ring = stroke(d, radius, .026, aa);
        o = o * (1 - ring) + ring * mix(mid, vec3f(2), .55);
        a = max(a, ring);
        o += mid * .16 * exp(-abs(d - radius) * 12) * (1 - ring);
    }
    if b.now.w > 0 { o = dot(o, vec3f(.2, .5, .3)) * vec3f(.55, .45, .75); }
    return finish(o * opacity, a * opacity, i.p.xy);
}

struct P { @builtin(position) p: vec4f, @location(0) @interpolate(flat) c: vec4f }

@vertex fn vs_pieces(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> P {
    let b = c.balls[k];
    let t = b.now.z;
    let n = f32(i / 3);
    let left = 1 - t / .6;
    if t < 0 || left <= 0 { return P(vec4f(0), vec4f(0)); }
    let h = 1 - 2 * (n + .5) / 48;
    let angle = n * 2.39996 + b.at.y;
    let r1 = hash1(n + b.at.y);
    let r2 = hash1(n * 3.1 + b.at.z);
    let out = vec3f(sqrt(1 - h * h) * vec2f(cos(angle), sin(angle)), h);
    let side = normalize(cross(out, vec3f(.3, .2, 1)));
    let spin = t * (6 + 14 * r2);
    let e1 = side * cos(spin) + out * sin(spin);
    let e2 = cross(out, side);
    var tri = array<vec2f, 3>(vec2f(-.9, -.6), vec2f(1, -.4), vec2f(-.1, 1));
    let q = tri[i % 3] * b.at.w * (.10 + .20 * r1) * sqrt(left);
    var w = b.at.xyz + out * b.at.w * (.85 + (1 - exp(-t * 6)) * (.9 + 2.2 * r2)) + e1 * q.x + e2 * q.y;
    w.z -= 260 * t * t;
    let hold = b.look.x > 0;
    let mid = select(vec3f(1.5, .50, .03), vec3f(.03, .42, 1.5), hold);
    let hot = select(vec3f(2.2, 1.5, .4), vec3f(.8, 1.7, 2.1), hold);
    let light = mix(mid, hot, r1 * saturate(1.3 - t * 3)) * (.55 + .6 * abs(cos(spin)));
    return P(vec4f(w, 1) * c.vp, vec4f(light, 1) * saturate(left * 2.5));
}
@fragment fn ps_pieces(i: P) -> @location(0) vec4f { return finish(i.c.rgb, i.c.a, i.p.xy); }

// For the still image that the editor shows.
@fragment fn ps_still(i: S) -> @location(0) vec4f {
    return vec4f(to_monitor(soft_tone(textureLoad(t_flat, vec2i(i.p.xy), 0).rgb)), 1);
}
