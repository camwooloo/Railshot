// What the interface is made of. kind: 0 color and picture, 1 numbers to picture, 2 portrait of an agent, 3 shield, 4 flames,
// 5 gradient, 6 blur, 7 cut letters, 8 the pieces that cut them, alone, 9 light.
struct Numbers {
    screen: vec2f,
    letters: f32,
    pad: f32,
    kind: f32,
    full: f32,
    time: f32,
    spare: f32,
    a: vec4f,
    b: vec4f,
}
@group(0) @binding(0) var<uniform> q: Numbers;
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var t1: texture_2d<f32>;
@group(1) @binding(2) var t2: texture_2d<f32>;
@group(1) @binding(3) var t3: texture_2d<f32>;
@group(1) @binding(4) var s0: sampler;
@group(1) @binding(5) var s1: sampler;

struct Point {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) col: vec4f,
}

@vertex
fn vs(@location(0) at: vec2f, @location(1) uv: vec2f, @location(2) col: vec4f) -> Point {
    return Point(vec4f(at.x * 2 / q.screen.x - 1, 1 - at.y * 2 / q.screen.y, 0, 1), uv, col);
}

fn shown(c0: vec3f) -> vec3f {
    let c = max(c0, vec3f(0));
    return select(1.055 * pow(c, vec3f(1 / 2.4)) - .055, c * 12.92, c <= vec3f(.0031308));
}

const PI = 3.14159265;

// high: times the second axis repeats
fn sparks(uv: vec2f, high: f32) -> f32 {
    let beat = round(sin(q.time * 4 * PI));
    var rows = round(abs(beat * .1 + sin(uv.y * high * .75 * 2.855993)));
    let thin = max(sin((uv.x * 2 + q.time + .2) * PI), 0) * round(sin((uv.y * high * 2 + .2) * 2.855993));
    rows *= min(abs(beat * .1 + sin((uv.x * 3 + q.time) * PI)), 1);
    let steps = floor((1 - uv.y) * vec2f(3, 4));
    let side = (1 - uv.x) * saturate(uv.x * 10);
    let edge = 1 - saturate(uv.x * 8) * (1 - uv.x);
    let fades = select(pow(vec2f(max(side, 1e-6)), vec2f(steps.x * .666667 + .5, steps.y + .5)), vec2f(0), side <= 0);
    let a = select(round(thin * fades.x + .3), 0, side <= 0);
    let b = select(round(rows * fades.y + .3), 0, side <= 0);
    let around = select(1 - edge * edge, 1, edge <= 0);
    let around2 = select(1 - edge * edge * edge * edge, 1, edge <= 0);
    let wave = sin((uv.x + q.time) * PI);
    let lines = sin(uv.y * high * 2.855993);
    let low = beat * .05 - .3;
    let hole = round(around * max(wave + low, 0) * round(lines + low));
    let full = round(around2 * max(wave, 0) * round(lines));
    return saturate(saturate(saturate(a + b) + full) - hole);
}

// a picture, or a letter, which has its opacity and how white it is
fn seen(uv: vec2f) -> vec4f {
    let t = textureSample(t0, s0, uv);
    return select(t, vec4f(t.ggg, t.r), q.letters > .5);
}

@fragment
fn ps(i: Point) -> @location(0) vec4f {
    return i.col * seen(i.uv);
}

@fragment
fn ps_light(i: Point) -> @location(0) vec4f {
    return vec4f(shown(pow(textureSample(t0, s0, i.uv).rgb, vec3f(2.2)) * q.a.rgb), 0);
}

@fragment
fn ps_material(i: Point) -> @location(0) vec4f {
    let uv = i.uv;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if q.kind > 7.5 { return vec4f(i.col.rgb, i.col.a * sparks(uv.yx, q.full)); }
    if q.kind > 6.5 {
        var t = textureSampleGrad(t0, s0, uv, dx, dy);
        return vec4f(i.col.rgb, i.col.a * select(t.a, t.r, q.letters > .5) * sparks(uv * q.a.xy + q.a.zw, 1));
    }
    if q.kind < 1.5 {
        let t = textureSampleGrad(t0, s0, uv, dx, dy);
        return vec4f(shown(t.rgb), t.a) * i.col;
    }
    if q.kind < 2.5 {
        let t = textureSampleGrad(t0, s0, uv, dx, dy);
        let behind = textureSampleGrad(t0, s0, uv - vec2f(.04, 0), dx, dy).a;
        return vec4f(mix(shown(q.a.rgb), t.rgb, t.a), saturate(max(select(1, t.a, uv.x >= .4), behind)) * i.col.a);
    }
    if q.kind < 3.5 {
        let t = textureSampleGrad(t0, s0, uv, dx, dy).rgb;
        let empty = ceil(saturate(1 - q.full - uv.y));
        let inside = (1 - t.r) * t.b;
        let alpha = saturate(saturate(inside - empty) * q.a.a + t.r * q.b.a);
        return vec4f(shown(q.a.rgb * inside + q.b.rgb * t.r), alpha * i.col.a);
    }
    if q.kind < 4.5 {
        let noise = 1 - textureSampleGrad(t1, s1, uv - vec2f(q.time, 0), dx, dy).r;
        let c = uv + noise * .1 - .5;
        let d = min(length(c), .7);
        var round_ = saturate(sqrt(max(.49 - d * d, 0)) / .7);
        round_ = select(pow(round_ * .7, 2), 0, round_ <= 0);
        let r = vec2f(uv.y, 1 - uv.x);
        let n = floor(fract(q.time) * vec2f(16, 4));
        let m = floor(fract(q.time * 1.5) * vec2f(12, 3));
        let rx = vec2f(dx.y, -dx.x);
        let ry = vec2f(dy.y, -dy.x);
        let flames = textureSampleGrad(t0, s1, (r + n) * .25, rx * .25, ry * .25).a;
        let third = vec2f(.25, 1. / 3);
        let smoke = textureSampleGrad(t2, s1, (r + m) * third, rx * third, ry * third).a;
        let shape = textureSampleGrad(t3, s0, uv, dx, dy).r;
        let alpha = saturate((flames * .35 + round_ + smoke) * pow(shape, 1.5) * q.full);
        return vec4f(shown(q.a.rgb), alpha * i.col.a);
    }
    if q.kind > 5.5 {
        var sum = vec3f(0);
        var all = 0f;
        for (var y = -5; y <= 5; y++) {
            for (var x = -5; x <= 5; x++) {
                let w = exp(-f32(x * x + y * y) / 12.5);
                let at = (i.pos.xy + vec2f(vec2i(x, y)) * q.full) / q.a.xy;
                sum += textureSampleLevel(t1, s0, saturate(at), 0).rgb * w;
                all += w;
            }
        }
        return vec4f(sum / all, i.col.a);
    }
    let x = uv.x;
    return vec4f(i.col.rgb, saturate(1.5 * (x + x * x * x - x * x)) * i.col.a);
}
