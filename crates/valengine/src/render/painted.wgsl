
// What a program of the game finds around it when the scene paints with it. The lines of the camera and of the material, in groups of four:
@group(3) @binding(0) var<uniform> p_view: array<vec4f, 256>;
@group(3) @binding(1) var<storage, read> p_numbers: array<vec4f>;
var<private> p_baked: array<vec4f, 8>;
var<private> p_place: array<vec4f, 31>;
var<private> p_sun: array<vec4f, 2>;
var<private> p_gone: bool;

struct Inputs {
    uv01: vec4f,
    uv23: vec4f,
    color: vec4f,
    baked: vec4f,
    world: vec4f,
    tangent: vec4f,
    normal: vec4f,
    at: vec4f,
    front: u32,
}

fn p_bits(x: u32) -> u32 { return x; }

fn painted(q: Inputs) -> vec4f {
    var o0 = vec4u();
//@program
    return bitcast<vec4f>(o0);
}

@fragment fn ps_painted(i: V, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let e = pieces[i.id];
    if e.glow != 0 {  // what the map lights in a color of its own
        let own = plain(i);
        if m.uses.w == 2 { return vec4f(own.rgb * own.a, own.a); }
        return own;
    }
    const AIR = vec4f(0, 0, 0, 1);
    var k: Inputs;
    k.uv01 = vec4f(i.uv, i.uv1);
    k.uv23 = i.uv23;
    k.color = i.color;
    k.baked = vec4f(i.l, 0, 0);
    k.world = vec4f(i.w, 1);
    k.tangent = vec4f(i.tangent.xyz, 0);
    k.normal = vec4f(normalize(i.n), i.tangent.w);
    k.at = i.p;
    k.front = select(0u, 0xffffffffu, front == (e.mirrored != 0));
    if e.light >= 0 {
        p_baked[4] = e.e0;
        p_baked[5] = e.e1;  // its direction, that only some programs of Low read
        p_baked[6] = e.s0;
        p_baked[7] = e.s1;
    } else if e.s0.w > 0 {
        p_baked[6] = e.s0;  // the light of the air around it
        p_baked[7] = AIR;
    } else {
        // without baked light: that of the sun and of the sky, as the other materials take it
        let n = k.normal.xyz * select(1., -1., dot(i.n, q.eye.xyz - i.w) < 0);
        let sun = q.sun_color.rgb * saturate(dot(n, q.sun.xyz)) * shadow(i.w, n) * 2;
        let sky = mix(vec3f(.46, .42, .38), vec3f(.72, .84, 1), n.z * .5 + .5) * .35;
        p_baked[6] = vec4f((sun + sky) / q.indirect.rgb, log2(1.01858136));
        p_baked[7] = AIR;
    }
    let x = vec3f(e.a.x, e.b.x, e.c.x);
    let y = vec3f(e.a.y, e.b.y, e.c.y);
    let z = vec3f(e.a.z, e.b.z, e.c.z);
    let at = vec3f(e.a.w, e.b.w, e.c.w);
    p_place[2] = vec4f(x, 0);
    p_place[3] = vec4f(y, 0);
    p_place[4] = vec4f(z, 0);
    p_place[5] = vec4f(at, 1);
    // the way back, where the world begins in the camera or not does not matter: the tile is zero
    let size = dot(x, cross(y, z));
    let back0 = cross(y, z) / size;
    let back1 = cross(z, x) / size;
    let back2 = cross(x, y) / size;
    p_place[6] = vec4f(back0.x, back1.x, back2.x, 0);
    p_place[7] = vec4f(back0.y, back1.y, back2.y, 0);
    p_place[8] = vec4f(back0.z, back1.z, back2.z, 0);
    p_place[9] = vec4f(-(at.x * p_place[6].xyz + at.y * p_place[7].xyz + at.z * p_place[8].xyz), 1);
    p_place[29] = vec4f(e.lo.xyz, 0);
    p_place[30] = vec4f(e.hi.xyz, 0);
    let mid = (e.lo.xyz + e.hi.xyz) * .5;
    let far = abs(e.hi.xyz - e.lo.xyz) * .5;
    p_place[23] = vec4f(mid.x * x + mid.y * y + mid.z * z + at, length(far * vec3f(length(x), length(y), length(z))));
    p_sun[0] = vec4f(q.sun_color.rgb * 2.228, 0);
    p_sun[1] = vec4f(q.sun.xyz, 0);
    let r = painted(k);
    let rgb = max(vec3f(0), r.rgb);
    let color = fog(rgb, i.w);
    if p_gone { discard; }
    if m.uses.w == 2 {
        // what is added to the picture brings its opacity inside, and the fog only takes from it
        if has(33554432) { return vec4f(max(vec3f(0), color - fog(vec3f(0), i.w)), 0); }
        let a = saturate(r.a);
        return vec4f(color * a, a);
    }
    return vec4f(color, 1);
}
