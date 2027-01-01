// The plain blocks of the first maps, and everything that happens to the whole image.
struct Numbers {
    vp: mat4x4f,  // row by row: a place goes on its left
    bmin: vec4f,
    bmax: vec4f,
    color: vec4f,
    sun: vec4f,
    light: vec4f,  // sun, ambient, exposure
}
@group(0) @binding(0) var<uniform> q: Numbers;
@group(0) @binding(1) var t_img: texture_2d<f32>;
@group(0) @binding(2) var t_flash: texture_2d<f32>;
@group(0) @binding(3) var s_flash: sampler;

struct V {
    @builtin(position) p: vec4f,
    @location(0) w: vec3f,
    @location(1) n: vec3f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    var n6 = array<vec3f, 6>(vec3f(1, 0, 0), vec3f(-1, 0, 0), vec3f(0, 1, 0), vec3f(0, -1, 0), vec3f(0, 0, 1), vec3f(0, 0, -1));
    var corners = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(1, 1), vec2f(0, 0), vec2f(1, 1), vec2f(0, 1));
    let f = i / 6;
    let c = corners[i % 6];
    let side = select(1., 0., (f & 1) != 0);
    var u = vec3f(c.x, c.y, side);
    if f < 2 { u = vec3f(side, c.x, c.y); } else if f < 4 { u = vec3f(c.x, side, c.y); }
    var o: V;
    o.w = mix(q.bmin.xyz, q.bmax.xyz, u);
    o.n = n6[f];
    o.p = vec4f(o.w, 1) * q.vp;
    return o;
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let g = select(select(i.w.xy, i.w.xz, abs(i.n.y) > .5), i.w.yz, abs(i.n.x) > .5);
    let d = abs(fract(g / 100 - .5) - .5) / max(fwidth(g / 100), vec2f(1e-5));
    if q.color.w < -1 { return vec4f(q.color.rgb, 1); }
    let line = 1 - saturate(min(d.x, d.y));
    let base = q.color.rgb * (1 + q.color.w * line);
    let diffuse = saturate(dot(i.n, normalize(q.sun.xyz)));
    return vec4f(base * (diffuse * q.light.x * vec3f(1, .95, .85) * 1.6 + q.light.y * vec3f(.8, .9, 1) * (.75 + .25 * i.n.z)), 1);
}

@vertex fn vs_whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1) & 2), f32(i & 2)) * 2 - 1, 0, 1);
}

// Colors as the screen shows them (see begin_screen_colors); on the way back, only where something was drawn.
@fragment fn ps_to_screen(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return vec4f(tone(max(textureLoad(t_img, vec2i(p.xy), 0).rgb * q.light.z, vec3f(0))), 1);
}

struct Returned {
    @location(0) color: vec4f,
    @location(1) no_halo: f32,
}

@fragment fn ps_from_screen(@builtin(position) p: vec4f) -> Returned {
    let drawn = textureLoad(t_img, vec2i(p.xy), 0).rgb;
    let was = tone(max(textureLoad(t_flash, vec2i(p.xy), 0).rgb * q.light.z, vec3f(0)));
    let far = abs(sqrt(max(drawn, vec3f(0))) - sqrt(was));
    if max(far.r, max(far.g, far.b)) < .001 { discard; }
    return Returned(vec4f(max(untone(drawn), vec3f(0)) / q.light.z, 1), 1);
}

fn line_at(away: f32, wide: f32) -> f32 { return exp(-away * away / (wide * wide)); }

// Three hexagons of light on the floor. at: from the middle, in units of a screen of 1080 lines
fn platform(at: vec2f) -> f32 {
    var ring = array<vec3f, 3>(vec3f(780, 240, 18), vec3f(848, 419, 35), vec3f(924, 606, 56));  // height, how wide and how deep
    var corner = array<vec2f, 6>(vec2f(-1, 0), vec2f(-.52, -.86), vec2f(.52, -.86), vec2f(1, 0), vec2f(.56, 1.05), vec2f(-.56, 1.05));
    var lit = 0.;
    for (var k = 0; k < 3; k++) {
        var least = 1e4;
        let wide = ring[k].yz;
        let middle = vec2f(0, ring[k].x);
        for (var e = 0; e < 6; e++) {
            let start = middle + corner[e] * wide;
            let d = middle + corner[(e + 1) % 6] * wide - start;
            let v = at - start;
            least = min(least, length(v - d * saturate(dot(v, d) / dot(d, d))));
        }
        lit += line_at(least, 1.7) + .32 * line_at(least, 7);
    }
    return lit;
}

// The room of the Collection, in the colors of the monitor. t_img: what is behind the skin. bmin: 1 / size of the screen; color: how
// much of the picture is seen, how far to the right the room is, the panels at the sides and the platform; sun.x: time
@fragment fn ps_room(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let high = 1 / q.bmin.y;
    let unit = high / 1080;
    let left = p.x / unit;
    let here = vec2f(left - .5 / q.bmin.x / unit, p.y / unit);
    let at = vec2f(here.x - q.color.y, here.y);
    var c = mix(vec3f(.063, .094, .149), vec3f(.122, .133, .176), smoothstep(20., 330., at.y));
    let glow = (at - vec2f(-60, 930)) / vec2f(620, 210);
    c += vec3f(-.004, .055, .094) * exp(-dot(glow, glow));
    // thin lines that cross, with a light that runs along them
    for (var k = 0; k < 2; k++) {
        let side = select(-1., 1., k == 1);
        let across = at.x * .72 + side * at.y * .69 + 130;
        let along = at.x * .69 - side * at.y * .72;
        let n = floor(across / 470);
        let away = (fract(across / 470) - .5) * 470;
        let runs = pow(.5 + .5 * sin(along * .0036 + q.sun.x * .3 * side + n * 2.4), 8.);
        c += vec3f(.04, .14, .2) * line_at(away, 1) * (.13 + .55 * runs) + vec3f(.02, .07, .11) * line_at(away, 8) * runs * .22;
    }
    let u = vec2f(at.x / 2006 + .5, (at.y - 540) / 1128 + .5);  // a little larger than the screen, as in the game
    let picture = textureSampleLevel(t_img, s_flash, u, 0);
    let inside = smoothstep(0., .06, u.x) * smoothstep(0., .06, 1 - u.x);
    c = mix(c, picture.rgb, picture.a * q.color.x * inside);
    c += vec3f(.36, .47, .5) * platform(at) * .33 * q.color.w * saturate(1.25 - abs(at.x) / 640);
    var far = at - vec2f(0, 560);
    far /= vec2f(720, select(600., 440., far.y < 0));
    let panel = max(smoothstep(.86, 1.2, length(far)), 1 - smoothstep(438., 500., left));
    c = mix(c, vec3f(.031, .106, .161), panel * q.color.z);
    if q.sun.y < 1 {
        c = mix(to_monitor(tone(max(textureLoad(t_flash, vec2i(p.xy), 0).rgb * q.light.z, vec3f(0)))), c, q.sun.y);
    }
    // a grain too small to be seen, or the soft shades would show steps
    c += (fract(52.9829189 * fract(dot(p.xy, vec2f(.06711056, .00583715)))) - .5) / 255;
    return vec4f(max(untone(from_monitor(saturate(c))), vec3f(0)) / q.light.z, 1);
}

fn finished(at: vec2i, halo: vec3f) -> vec3f {
    var x = textureLoad(t_img, at, 0).rgb;
    if q.light.w == 1 { return x; }
    x = max(x * q.light.z, vec3f(0)) + halo;
    if q.light.w == 2 { return to_monitor(soft_tone(x)); }
    return to_monitor(tone(x));
}

// bmin: 1 / size of the screen; bmax: size of the image of the world, and whether it is another one
@fragment fn ps_finish(@builtin(position) p: vec4f) -> @location(0) vec4f {
    var halo = vec3f(0);
    if q.light.y > 0 { halo = textureSampleLevel(t_flash, s_flash, p.xy * q.bmin.xy, 0).rgb * q.light.y; }
    if q.bmax.z == 0 { return vec4f(finished(vec2i(p.xy), halo), 1); }
    // each point in its final color before they are mixed: a bright one would keep its edge jagged
    let at = p.xy * q.bmin.xy * q.bmax.xy - .5;
    let f = fract(at);
    let a = vec2i(floor(at));
    let last = vec2i(q.bmax.xy) - 1;
    var c: array<vec3f, 4>;
    for (var k = 0; k < 4; k++) { c[k] = finished(clamp(a + vec2i(k & 1, k >> 1), vec2i(0), last), halo); }
    return vec4f(mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.y), 1);
}

// The screen on the window, whatever the shape of each one. bmin: 1 / size of the window
@fragment fn ps_stretch(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(t_img, s_flash, p.xy * q.bmin.xy, 0).rgb, 1);
}

// Halo around bright things (bloom), with Unreal's gaussian math. bmin: 1 / target size; bmax: blur step and radius; color: tint
// of the stage; sun.x: there is a smaller stage to add.
@fragment fn ps_downscale(@builtin(position) p: vec4f) -> @location(0) vec4f {
    // half the size, average of 16 points. The first time it separates what glows, with the Ascent threshold (-0.5)
    let u = p.xy * q.bmin.xy;
    let s = q.bmin.xy * .25;
    var c = vec3f(0);
    for (var k = 0; k < 4; k++) {
        let at = u + s * vec2f(select(-1., 1., (k & 1) != 0), select(-1., 1., (k & 2) != 0));
        var one = textureSampleLevel(t_img, s_flash, at, 0).rgb;
        // no halo: as a plain wall
        if q.light.x > 0 { one = mix(one, min(one, vec3f(.3)), textureSampleLevel(t_flash, s_flash, at, 0).r); }
        c += one * .25;
    }
    if q.light.x > 0 {
        c = min(max(c * q.light.z, vec3f(0)), vec3f(1000));
        c *= saturate((dot(c, vec3f(.3, .59, .11)) + .5) * .5);
    }
    return vec4f(c, 1);
}

@fragment fn ps_blur(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let u = p.xy * q.bmin.xy;
    var c = vec3f(0);
    var t = 0.;
    let n = i32(ceil(q.bmax.z));
    for (var k = -n; k <= n; k++) {
        let d = f32(k) / q.bmax.z;
        let g = exp(-16.7 * d * d);
        c += textureSampleLevel(t_img, s_flash, u + q.bmax.xy * f32(k), 0).rgb * g;
        t += g;
    }
    c *= q.color.rgb / t;
    if q.sun.x > 0 { c += textureSampleLevel(t_flash, s_flash, u, 0).rgb; }
    return vec4f(c, 1);
}
