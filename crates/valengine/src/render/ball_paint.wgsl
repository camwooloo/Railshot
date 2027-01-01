struct Ball {
    // from the eye to the middle of the image and to its edges, 1 cm ahead
    ahead: vec4f, right: vec4f, up: vec4f,
    center: vec4f,  // from the eye; w: radius
    color: vec4f,
    how: vec4f,  // sharpness of the edge, how far the nearest thing drawn can be, what is always there
    // of the sight, instead: color.w from where it begins; center.w in how much it covers; how.x what the color takes to turn; how.z the end
}
struct V { @builtin(position) p: vec4f, @location(0) at: vec2f }

@group(0) @binding(0) var<uniform> q: Ball;
@group(1) @binding(0) var t_depth: texture_depth_2d;

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let at = vec2f(select(-1., 3., i == 1), select(-1., 3., i == 2));
    return V(vec4f(at, 0., 1.), at);
}

@fragment fn ps(i: V) -> @location(0) vec4f {
    let z = textureLoad(t_depth, vec2i(i.p.xy), 0);
    let at = (q.ahead.xyz + q.right.xyz * i.at.x + q.up.xyz * i.at.y) * (q.how.y / max(z, 1e-7));
    let inside = 1. - abs(distance(at, q.center.xyz) - 1.) / max(1e-5, q.center.w);
    return vec4f(q.color.rgb, saturate(q.how.z + inside * q.how.x) * q.color.a);
}

struct Covers { @location(0) color: vec4f, @builtin(frag_depth) depth: f32 }

@fragment fn ps_sight(i: V) -> Covers {
    let z = textureLoad(t_depth, vec2i(i.p.xy), 0);
    let way = q.ahead.xyz + q.right.xyz * i.at.x + q.up.xyz * i.at.y;  // 1 cm ahead
    let slant = length(way);
    let away = min(q.how.z, slant * q.how.y / max(z, 1e-7)) - q.color.w;
    let color = mix(q.color.rgb, q.center.rgb, saturate(away / slant / q.how.x));
    return Covers(vec4f(color, saturate(away / q.center.w)), max(z, q.how.y * slant / q.how.z));
}
