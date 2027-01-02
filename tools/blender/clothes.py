"""Makes one piece of clothing for Railshot's characters, with nothing but Blender and the numpy inside it.

Everything is in metres, Y up, looking towards +Z, and her left is +X, on the body that `body.py` has. A piece is made of nets: points in
rows and columns. The engine paints it in any colour, makes it fit every body and lets it move with the bones."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, json, math, struct, zlib, numpy as np
import body as B
from body import smooth, curve, ARM, arm

MOST = 20_000        # triangles of a piece. 3,000 to 8,000 is usual
OUT = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "."

# ---- Nets

class Net:
    """Points in rows (v, from above to below or along an arm) and columns (u, around from the front over her left side)."""
    def __init__(s, pos, closed=True): s.pos, s.closed, s.sleeve, s.leg, s.hold = np.asarray(pos, float), closed, False, False, None
    def faces(s, first=0):
        r, c = s.pos.shape[:2]; i = first + np.arange(r * c).reshape(r, c)
        if s.closed: i = np.concatenate([i, i[:, :1]], 1)
        return np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    def normals(s):
        p = np.concatenate([s.pos[:, -1:], s.pos, s.pos[:, :1]], 1) if s.closed else s.pos
        n = np.cross(np.gradient(p, axis=0), np.gradient(p, axis=1)); n = n[:, 1:-1] if s.closed else n
        n /= np.linalg.norm(n, axis=-1, keepdims=True) + 1e-12
        return n
    def whole(s, a): return np.concatenate([a, a[:, :1]], 1) if s.closed else a
    def at(s, a, v, u):
        """Values of a net between its points, v and u from 0 to 1."""
        a = s.whole(a); y = np.clip(np.asarray(v, float), 0, 1) * (a.shape[0] - 1); u = np.asarray(u, float)
        x = (u % 1.0 if s.closed else np.clip(u, 0, 1)) * (a.shape[1] - 1)
        j, i = np.minimum(y.astype(int), a.shape[0] - 2), np.minimum(x.astype(int), a.shape[1] - 2); fy, fx = (y - j)[..., None], (x - i)[..., None]
        return (a[j, i] * (1 - fx) + a[j, i + 1] * fx) * (1 - fy) + (a[j + 1, i] * (1 - fx) + a[j + 1, i + 1] * fx) * fy

def wrap(rings, rows=40, around=72, side=(1, 0, 0), wave=None):
    """A tube through rings of (middle, half width, half depth), with smooth steps. For a body, sleeves, legs, hoods and hats.
    wave(u, v) may push points out, in metres. Column 0 is in front."""
    t = np.linspace(0, len(rings) - 1, rows); k = np.arange(len(rings)); R = [np.array([r[i] for r in rings], float) for i in range(3)]
    def through(a):
        # An even curve that passes every ring and never swings beyond them.
        i = np.minimum(t.astype(int), len(rings) - 2); f = t - i; d = np.diff(a, axis=0); m = np.zeros_like(a); m[0], m[-1] = d[0], d[-1]
        m[1:-1] = np.where(d[:-1] * d[1:] > 0, 2 * d[:-1] * d[1:] / (d[:-1] + d[1:] + 1e-12 * np.sign(d[:-1] + d[1:] + 1e-30)), 0)
        f = f.reshape(-1, *[1] * (a.ndim - 1)); return a[i] * (2 * f ** 3 - 3 * f ** 2 + 1) + m[i] * (f ** 3 - 2 * f ** 2 + f) + a[i + 1] * (3 * f ** 2 - 2 * f ** 3) + m[i + 1] * (f ** 3 - f ** 2)
    at, w, d = [through(r) for r in R]; way = np.gradient(at, axis=0); way /= np.linalg.norm(way, axis=1, keepdims=True) + 1e-12
    x = np.array(side, float) - way * (way @ np.array(side, float))[:, None]; x /= np.linalg.norm(x, axis=1, keepdims=True); z = np.cross(x, way); z *= np.sign(z[:, 2:3] + 1e-9)
    a = np.arange(around) / around * math.tau
    p = at[:, None] + x[:, None] * (np.sin(a)[None, :, None] * w[:, None, None]) + z[:, None] * (np.cos(a)[None, :, None] * d[:, None, None])
    if wave is not None:
        v, u = np.meshgrid(np.linspace(0, 1, rows), np.arange(around) / around, indexing="ij"); p += (p - at[:, None]) / (np.linalg.norm(p - at[:, None], axis=-1, keepdims=True) + 1e-12) * np.asarray(wave(u, v))[..., None]
    return Net(p)

def torso(loose=.02, top=1.335, hem=.96, flare=0.0, band=False, **more):
    """Around the chest from the neck to the hem, this much wider than the body. With a `band`, as on a jumper, the hem stays where it is."""
    ys = [y for y in (1.335, 1.313, 1.278, 1.235, 1.185, 1.13, 1.08, 1.03, .97, .91, .84, .76) if hem + .012 < y < top - .008]; ys = [top] + ys + [hem]
    wide = lambda y: curve([(.76, .150), (.86, .138), (.93, .140), (.98, .128), (1.03, .116), (1.08, .116), (1.13, .126), (1.185, .140), (1.235, .150), (1.278, .153), (1.313, .124), (1.335, .084)], y)
    deep = lambda y: curve([(.76, .120), (.86, .110), (.93, .114), (.98, .104), (1.03, .092), (1.08, .092), (1.13, .099), (1.185, .109), (1.235, .101), (1.278, .085), (1.313, .070), (1.335, .060)], y)
    full = lambda y: loose * smooth(1.345, 1.26, y) + .006 + flare * smooth(1.15, hem, y)
    n = wrap([((0, y, -.014 * smooth(1.2, 1.31, y)), float(wide(y) + full(y)), float(deep(y) + full(y))) for y in ys], **more)
    n.hold = lambda u, v: np.maximum(smooth(.16, .04, v), smooth(.84, .93, v) if band else 0); return n

def sleeve(s, loose=.02, start=0.0, end=.44, cuff=None, **more):
    """On her left arm with s = 1, on the right one with s = -1. `start` and `end` are metres from the shoulder: the elbow is at 0.25, the wrist at 0.46."""
    thick = lambda f: curve([(0, .047), (.055, .046), (.13, .040), (.25, .034), (.33, .033), (.42, .025), (.48, .021)], f)
    full = lambda f: loose * smooth(-.06, .08, f); far = np.linspace(start, end, 8); more.setdefault("around", 40); more.setdefault("rows", 30)
    rings = [(arm(s, f), float(thick(f) + full(f)), float(thick(f) + full(f) + .003)) for f in far]
    # It begins inside the body of the piece, so that no gap opens.
    rings = [((s * .085, 1.288, -.010), .030, .040), ((s * .115, 1.296, -.011), .046, .052)] + rings if start <= .01 else rings
    if cuff: rings += [(arm(s, end + .004), cuff, cuff + .002), (arm(s, end + .034), cuff, cuff + .002)]
    n = wrap(rings, **more); n.sleeve = True; k = 2 if start <= .01 else 0; last = len(rings) - 1
    # What lies inside the shoulder stays there, and so does the cuff.
    n.hold = lambda u, v: np.maximum(smooth((k + 1.2) / last, (k + .1) / last, v), smooth((last - 2.6) / last, (last - 1.8) / last, v) if cuff else 0); return n

def leg(s, loose=.02, start=.93, end=.10, hem=None, **more):
    """Down her left leg with s = 1. Heights from the hips (0.93) over the knee (0.485) to the ground (0). `hem` is the half width at the end."""
    ys = [start] + [y for y in (.90, .83, .72, .60, .485, .38, .28, .13) if end + .03 < y < start - .02] + [end]
    x = lambda y: .077 + curve([(.13, .008), (.38, .006), (.485, .005), (.83, -.004), (.95, -.016)], y); w = lambda y: curve([(.0, .034), (.13, .034), (.28, .044), (.485, .048), (.60, .054), (.72, .062), (.83, .067), (.95, .060)], y)
    z = lambda y: curve([(.13, -.012), (.28, -.009), (.485, .008), (.72, .002), (.95, -.004)], y); more.setdefault("around", 48)
    full = lambda y: loose * (.25 + .75 * smooth(start, start - .16, y)) + (0 if hem is None else (hem - float(w(end)) - loose) * smooth(start - .1, end, y))
    # The two legs never begin inside each other.
    side = lambda y: max(float(x(y)), float(w(y) + full(y)) * smooth(start, start - .12, y) + .003)
    n = wrap([((s * side(y), y, float(z(y))), float(w(y) + full(y)), float(w(y) * 1.1 + full(y))) for y in ys], **more); n.leg = True
    n.hold = lambda u, v: smooth(.22, .06, v); return n

def coat(loose=.045, top=1.335, hem=.35, flare=.10, open=.05, waist=1.06, folds=.012, rows=64, around=100):
    """A long coat that is open in front, from the neck to the hem. `open` is half of the gap in front at the hem, in turns, and a third of that at the chest.
    `flare` widens the hem, `folds` gives it pleats below the waist."""
    ys = np.concatenate([np.linspace(top, waist, int(rows * .5), endpoint=False), np.linspace(waist, hem, rows - int(rows * .5))]); t = np.linspace(0, 1, around)
    wide = curve([(.0, .140), (.86, .138), (.93, .140), (.98, .128), (1.03, .116), (1.08, .116), (1.13, .126), (1.185, .140), (1.235, .150), (1.278, .153), (1.313, .124), (1.335, .084)], ys)
    deep = curve([(.0, .112), (.86, .110), (.93, .114), (.98, .104), (1.03, .092), (1.08, .092), (1.13, .099), (1.185, .109), (1.235, .101), (1.278, .085), (1.313, .070), (1.335, .060)], ys)
    low = smooth(waist, hem, ys) * .35 + np.clip((waist - ys) / (waist - hem), 0, 1) ** .6 * .65; full = loose * smooth(1.35, 1.27, ys) + .006 - .016 * np.exp(-((ys - waist) / .05) ** 2) + flare * low
    gap = open * (.35 + .65 * low); a = (gap[:, None] + (1 - 2 * gap[:, None]) * t) * math.tau
    wave = folds * np.sqrt(low)[:, None] * (np.sin(a * 9) + .5 * np.sin(a * 14 + 1.7)); z = -.014 * smooth(1.2, 1.31, ys)
    n = Net(np.stack([np.sin(a) * ((wide + full)[:, None] + wave), np.broadcast_to(ys[:, None], a.shape), z[:, None] + np.cos(a) * ((deep + full + .048 * smooth(waist - .03, waist - .16, ys))[:, None] + wave)], -1), False); belt = (top - waist) / (top - hem)
    at = np.interp(np.linspace(0, 1, rows), np.linspace(0, 1, rows), ys); n.hold = lambda u, v: np.maximum(smooth(.10, .03, v), np.exp(-((at[:, None] - waist) / .02) ** 2)); return n

def hood(big=1.0, rows=15, around=48):
    """A hood that lies on the back: a thick roll around the neck, deepest behind. Sew it on="chest"."""
    a = np.linspace(0, math.tau, around, endpoint=False); back = (1 - np.cos(a)) / 2; thick = (.016 + .026 * back) * big
    ring = np.stack([np.sin(a) * (.082 + .030 * back * big), 1.338 - .022 * (1 - back) - .010 * back, -.014 + np.cos(a) * (.070 + .050 * back * big)], -1); way = np.stack([np.sin(a), 0 * a, np.cos(a)], -1)
    return Net(np.stack([ring + way * (np.sin(q) * thick)[:, None] + np.array([0, 1, 0]) * (np.cos(q) * thick * (.9 + .5 * back))[:, None] for q in np.linspace(0, math.tau, rows)]))

def path(points, rows):
    """A smooth way through points, in even steps."""
    p = np.asarray(points, float); p = np.concatenate([2 * p[:1] - p[1:2], p, 2 * p[-1:] - p[-2:-1]]); out = []
    for i in range(1, len(p) - 2):
        f = np.linspace(0, 1, 24, endpoint=False)[:, None]; a, b, c, d = p[i - 1:i + 3]; out.append(.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f ** 2 + (3 * b - a - 3 * c + d) * f ** 3))
    q = np.concatenate(out + [p[-2:-1]]); far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]; t = np.linspace(0, far[-1], rows); return np.stack([np.interp(t, far, q[:, i]) for i in range(3)], -1)

def band(points, face, wide=.025, thick=.004, rows=None):
    """A flat strap along `points`. `face` is the direction that its front looks to, one for all or one for each point. That front has u from 0.75 to 1 in the picture. `wide` may be one number for each point."""
    p = np.asarray(points, float); f = np.broadcast_to(np.asarray(face, float), p.shape); wide = np.broadcast_to(np.asarray(wide, float), len(p))
    if rows: k = np.linspace(0, 1, len(p)); t = np.linspace(0, 1, rows); p = path(p, rows); f = np.stack([np.interp(t, k, f[:, i]) for i in range(3)], -1); wide = np.interp(t, k, wide)
    way = np.gradient(p, axis=0); round_ = np.linalg.norm(p[0] - p[-1]) < 1e-6
    if round_: way[0] = way[-1] = p[1] - p[-2]
    way /= np.linalg.norm(way, axis=1, keepdims=True) + 1e-12; side = np.cross(way, f); side /= np.linalg.norm(side, axis=1, keepdims=True) + 1e-12; out = np.cross(side, way)
    cut = np.array([(.44, 1), (.5, 0), (-.5, 0), (-.44, 1)]); return Net(p[:, None] + side[:, None] * (cut[:, 0] * wide[:, None])[..., None] + out[:, None] * (cut[:, 1] * thick)[None, :, None])

def strap(net, points, wide=.025, thick=.004, off=.003, rows=40):
    """A strap that lies on a net, through points (u, v) of it. (0, .5) to (1, .5) goes all the way around. Its bones are those of the net below: sew it with on=net."""
    k = np.linspace(0, 1, len(points)); t = np.linspace(0, 1, rows); u, v = [np.interp(t, k, [q[i] for q in points]) for i in (0, 1)]; n = net.normals()
    if (n * (net.pos - net.pos.mean(1, keepdims=True))).sum() < 0: n = -n
    f = net.at(n, v, u); f /= np.linalg.norm(f, axis=-1, keepdims=True); b = band(net.at(net.pos, v, u) + f * off, f, wide, thick); b.lies = (net, v, u); return b

def cord(points, thick=.003, around=6, rows=None):
    """A round cord or wire along points. The same point at both ends closes it."""
    p = path(points, rows) if rows else np.asarray(points, float); way = np.gradient(p, axis=0)
    if np.linalg.norm(p[0] - p[-1]) < 1e-6: way[0] = way[-1] = p[1] - p[-2]
    way /= np.linalg.norm(way, axis=1, keepdims=True) + 1e-12; x = np.cross(way, [.31, .2, .93]); x /= np.linalg.norm(x, axis=1, keepdims=True); y = np.cross(way, x); a = np.arange(around) / around * math.tau
    return Net(p[:, None] + (x[:, None] * np.cos(a)[None, :, None] + y[:, None] * np.sin(a)[None, :, None]) * thick)

def buckle(net, u, v, wide=.034, high=.034, thick=.0032, off=.006, turn=0.0):
    """A frame with a bar, lying on a net or a strap at (u, v). Sew it with on=net, colour="detail" or "trim"."""
    n = net.normals()
    if (n * (net.pos - net.pos.mean(1, keepdims=True))).sum() < 0: n = -n
    at, f = net.at(net.pos, v, u), net.at(n, v, u); f = f / np.linalg.norm(f); x = net.at(net.pos, v, u + .01) - net.at(net.pos, v, u - .01 if net.closed or u > .01 else u); x -= f * (x @ f); x /= np.linalg.norm(x); y = np.cross(f, x); c, s = math.cos(turn), math.sin(turn); x, y = x * c + y * s, y * c - x * s
    q = [(-.5, 0), (-.5, .42), (-.42, .5), (.42, .5), (.5, .42), (.5, -.42), (.42, -.5), (-.42, -.5), (-.5, -.42), (-.5, 0), (.5, 0)]; b = cord([at + f * off + x * a * wide + y * b * high for a, b in q], thick, 6); b.lies = (net, np.full(len(q), float(v)), np.full(len(q), float(u))); return b

# ---- Falling

def fall(nets, hold=None, frames=40, stiff=8.0, heavy=.2, gravity=.7, long=1.0, body=True, together=False, shoes=False, calm=2):
    """Lets nets fall on the body as cloth, and changes them. `hold` has one entry for each net: how firmly its points stay, 1 not at all
    movable, either an array (rows, columns) or a function of (u, v). Without it a torso stays at the neck, a sleeve at the shoulder and the cuff, a leg at the hips, and anything else in its first row. `stiff`: 1 silk, 8 cotton, 40 thick canvas.
    `long` makes the cloth longer than where it starts, so that it falls in folds: 1.05 to 1.2. Each net falls by itself, unless they are
    `together`: then they also push each other away, and must not touch at the start. `calm` smooths out the small crinkles that cloth has before it lies still: 0 keeps them all, 12 leaves only broad folds."""
    groups = [nets] if together else [[n] for n in nets]; holds = list(hold) if hold else [None] * len(nets); k = 0
    for g in groups:
        # A sleeve goes over the arm, and everything else would only be torn by it.
        B.reset(); body and B.body(shoes=shoes, arms=any(n.sleeve for n in g), slim=.003)
        if body and any(n.leg for n in g):
            # A wall between the legs, or the cloth of one would cross over to the other.
            q = [(x, y, z) for x in (-.001, .001) for y, z in ((0, -.4), (0, .4), (.82, .4), (.82, -.4))]
            w = B.add("Middle", q, [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]); w.modifiers.new("Collision", "COLLISION"); w.collision.thickness_outer = .002; w.collision.thickness_inner = .02; w.collision.cloth_friction = 0
        pos = np.concatenate([n.pos.reshape(-1, 3) for n in g]); faces, first, pin, pat = [], 0, [], []
        for n in g:
            r, c = n.pos.shape[:2]; faces += [tuple(f) for f in n.faces(first)]; first += r * c; v, u = np.meshgrid(np.linspace(0, 1, r), np.arange(c) / c, indexing="ij")
            h = n.hold if holds[k] is None else holds[k]; k += 1; pin.append(np.broadcast_to((v == 0) * 1.0 if h is None else h(u, v) if callable(h) else np.asarray(h, float), (r, c)).ravel()); pat.append((n.pos[:1] + (n.pos - n.pos[:1]) * long).reshape(-1, 3))
        o = B.add("Piece", pos, faces); o.shape_key_add(name="Basis"); key = o.shape_key_add(name="Pattern"); key.data.foreach_set("co", np.concatenate(pat).astype(np.float32).ravel())
        def first_step(f, o=o, key=key):
            if f == 1: o.modifiers["Cloth"].settings.rest_shape_key = key
        end = B.cloth(o, np.concatenate(pin), frames, tension=60, shear=20, bend=stiff, mass=heavy, quality=5, weight=gravity, gap=.002, on_frame=first_step)
        if not np.isfinite(end).all() or np.abs(end).max() > 3: raise SystemExit("the cloth flew apart: hold more of it, use fewer steps, or begin further from the body")
        first = 0
        for n in g: m = n.pos.shape[0] * n.pos.shape[1]; n.pos = end[first:first + m].reshape(n.pos.shape); first += m
        for n in g:
            for _ in range(calm):
                p = np.concatenate([n.pos[:, -1:], n.pos, n.pos[:, :1]], 1) if n.closed else np.pad(n.pos, ((0, 0), (1, 1), (0, 0)), "edge"); n.pos = n.pos * .5 + (p[:, 2:] + p[:, :-2]) * .25
                n.pos[1:-1] = n.pos[1:-1] * .5 + (n.pos[2:] + n.pos[:-2]) * .25
    return nets

# ---- Bones

def shares(pos, on):
    """Which bones move a point. `on`: body, left arm, right arm, left leg, right leg, head, hips, chest, left foot, right foot, or a bone's own name."""
    y = pos[..., 1]; one = np.ones_like(y); side = "Left" if on.startswith("left") else "Right"; s = 1 if side == "Left" else -1
    if on == "body":
        spine = smooth(1.20, 1.07, y); hip = .92 * smooth(1.08, 1.0, y); thigh = .62 * smooth(.92, .60, y); left = smooth(-.07, .07, pos[..., 0]); neck = .5 * smooth(1.33, 1.37, y)
        return {"Neck": neck, "Chest": (1 - spine) * (1 - neck), "Spine": spine * (1 - hip), "Hips": spine * hip * (1 - thigh), "LeftUpperLeg": spine * hip * thigh * left, "RightUpperLeg": spine * hip * thigh * (1 - left)}
    if on.endswith(" arm"):
        far = (pos[..., 0] * s - .142) * ARM[0] + (y - 1.292) * ARM[1]; low = smooth(.19, .31, far); up = smooth(-.075, .05, far); chest = .6 * smooth(-.01, -.065, far)
        return {"Chest": chest * (1 - up), side + "Shoulder": (1 - chest) * (1 - up), side + "UpperArm": up * (1 - low), side + "LowerArm": up * low}
    if on.endswith(" leg"):
        up, knee, foot = smooth(.80, .965, y), smooth(.58, .40, y), .25 * smooth(.16, .05, y)
        return {"Hips": up, side + "UpperLeg": (1 - up) * (1 - knee), side + "LowerLeg": (1 - up) * knee * (1 - foot), side + "Foot": (1 - up) * knee * foot}
    if on.endswith(" foot"): toes = smooth(.055, .105, pos[..., 2]); return {side + "Foot": 1 - toes, side + "Toes": toes}
    return {{"head": "Head", "hips": "Hips", "chest": "Chest"}.get(on, on): one}

# ---- The picture

def blur(a, sigma, wrap_x):
    for axis, s in ((0, sigma[0]), (1, sigma[1])):
        if s < .3: continue
        r = int(3 * s + 1); k = np.exp(-.5 * (np.arange(-r, r + 1) / s) ** 2); k /= k.sum(); a = np.moveaxis(a, axis, 0); n = a.shape[0]
        i = np.arange(-r, n + r); i = i % n if axis == 1 and wrap_x else np.clip(i, 0, n - 1); p = a[i]; m = n + 4 * r + 1
        a = np.moveaxis(np.fft.irfft(np.fft.rfft(p, m, 0) * np.fft.rfft(k, m).reshape(-1, *[1] * (p.ndim - 1)), m, 0)[2 * r:2 * r + n], 0, axis)
    return a

class Piece:
    """One piece of clothing. `replaces`: nothing (it goes on top), top, bottom, shoes or head. `mirror`: it is the left one of a pair."""
    def __init__(s, about="", replaces="nothing", color="#45464e", detail="#18a9a4", mirror=False, size=1024, trim="#b9b4ac"):
        if replaces not in ("nothing", "top", "bottom", "shoes", "head"): raise SystemExit(f"replaces can't be {replaces}")
        s.info = dict(about=about, replaces=replaces, color=color, detail=detail, trim=trim, mirror=mirror); s.n = size
        s.ink, s.shade, s.second, s.third = np.zeros((size, size)), np.ones((size, size)), np.zeros((size, size)), np.zeros((size, size)); s.chains = []; s.parts, s.taken = [], []
    def region(s, r):
        x0, y0, x1, y1 = r
        if not (0 <= x0 < x1 <= 1 and 0 <= y0 < y1 <= 1): raise SystemExit(f"the region {r} must be (left, top, right, bottom), from 0 to 1")
        return [round(v * s.n) for v in r]
    def keep(s, pos, nor, uv, w, name="cloth"):
        r, c = pos.shape[:2]; i = np.arange(r * c).reshape(r, c); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); P, N = pos.reshape(-1, 3), nor.reshape(-1, 3)
        if (np.cross(P[f[:, 2]] - P[f[:, 0]], P[f[:, 3]] - P[f[:, 1]]) * N[f[:, 0]]).sum() < 0: f = f[:, ::-1]
        f = np.concatenate([f[:, [0, 1, 2]], f[:, [0, 2, 3]]]); f = f[np.linalg.norm(np.cross(P[f[:, 1]] - P[f[:, 0]], P[f[:, 2]] - P[f[:, 0]]), axis=1) > 1e-10]
        s.parts.append((name, P, N, uv.reshape(-1, 2), {b: np.broadcast_to(v, (r, c)).ravel() for b, v in w.items()}, f))
    def sew(s, net, region, on="body", folds=1.0, inside=.10, colour="main", lining="main", swing=None):
        """Adds a net. `region` is its own place in the picture: (left, top, right, bottom) from 0 to 1, which nothing else may use.
        `folds`: how strongly the folds are drawn. `inside`: how much of the lower end also gets a lining, which is seen from below: 1 for an open coat.
        `colour` and `lining`: main, detail or trim. `swing` lets its lower part swing by itself, see swing_shares. `on` may also be the net that it lies on, as strap and buckle give it."""
        x0, y0, x1, y1 = s.region(region)
        for q in s.taken:
            if region[0] < q[2] and q[0] < region[2] and region[1] < q[3] and q[1] < region[3]: raise SystemExit(f"the regions {region} and {q} lie over each other")
        s.taken.append(region); nor = net.normals(); rows, cols = net.pos.shape[:2]; w = s.same(net, on) if isinstance(on, Net) else shares(net.pos, on)
        if swing: w = s.swing_shares(net, w, **swing)
        # Outwards is away from the middle of each row.
        if (nor * (net.pos - net.pos.mean(1, keepdims=True))).sum() < 0: nor = -nor
        net.nor, net.w, net.r = nor, w, region; P, N = net.whole(net.pos), net.whole(nor); c = P.shape[1]
        v, u = np.meshgrid(np.linspace(region[1], region[3], rows), np.linspace(region[0], region[2], c), indexing="ij"); W = {b: net.whole(a[..., None])[..., 0] for b, a in w.items()}
        s.keep(P, N, np.stack([u, v], -1), W)
        k = max(2, int(rows * inside)) if inside else 0
        if k:
            e = np.linspace(0, 1, k)[:, None, None]; mid = [region[0] + (region[2] - region[0]) * .5, region[1] + (region[3] - region[1]) * .5]
            # The inside of a whole coat is seen less than its outside, so it has every third row only. Small pieces keep all.
            r, q = np.r_[np.arange(0, k - 1, 3 if inside >= 1 and rows * cols > 1000 else 1), k - 1], np.arange(c); cut = lambda a: a[-k:][r][:, q]
            s.keep(cut(P) - cut(N) * (.009 if inside >= 1 else .003) * (1 - (.6 if inside >= 1 else 1) * e[r] ** 6), -cut(N), np.broadcast_to(s.spot(lining) or mid, (len(r), len(q), 2)), {b: cut(a) for b, a in W.items()}, "lining")
        if colour != "main": {"detail": s.second, "trim": s.third}[colour][y0:y1, x0:x1] = 1
        if folds > 0:
            h, wd = y1 - y0, x1 - x0; gv, gu = np.meshgrid(np.linspace(0, 1, h), np.linspace(0, 1, wd, endpoint=not net.closed), indexing="ij"); p, n = net.at(net.pos, gv, gu), net.at(nor, gv, gu)
            sv, su = np.median(np.linalg.norm(np.diff(p, axis=0), axis=-1)) + 1e-9, np.median(np.linalg.norm(np.diff(p, axis=1), axis=-1)) + 1e-9
            sunk = lambda m: ((blur(p, (m / sv, m / su), net.closed) - p) * n).sum(-1)
            # A round limb lies deeper than its own average everywhere. Only what is deeper than its surroundings is a fold.
            fine, broad = sunk(.008), sunk(.024); fine -= blur(fine, (.03 / sv, .03 / su), net.closed); fine = blur(fine, (1.5, 1.5), net.closed); broad -= blur(broad, (.06 / sv, .06 / su), net.closed)
            s.ink[y0:y1, x0:x1] = np.maximum(s.ink[y0:y1, x0:x1], smooth(.0007, .0015, fine * folds)); s.shade[y0:y1, x0:x1] = np.minimum(s.shade[y0:y1, x0:x1], 1 - .85 * smooth(.0012, .0055, broad * folds))
        return net
    def spot(s, colour):
        """Linings in another colour take it from the last hundredth of the picture."""
        if colour == "main": return None
        if any(r[3] > .985 for r in s.taken): raise SystemExit("for a lining in another colour, all regions have to end at .985")
        m = s.n; (s.second if colour == "detail" else s.third)[int(m * .99):, :m // 2 if colour == "detail" else m] = 1
        if colour == "trim": s.third[int(m * .99):, :m // 2] = 0
        return [.25 if colour == "detail" else .75, .996]
    def same(s, net, on):
        """The bones of the place on another net where this one lies."""
        if not hasattr(on, "w"): raise SystemExit("sew the net below it first")
        if getattr(net, "lies", (None,))[0] is not on: raise SystemExit("on can only be the net that strap or buckle was made for")
        _, v, u = net.lies; return {b: np.broadcast_to(on.at(a[..., None], v, u), net.pos.shape[:2]).copy() for b, a in on.w.items()}
    def swing_shares(s, net, w, top=.45, across=9, steps=3, on="Hips", stiff=30.0, thick=.02, legs=0.0):
        """Everything of a net below `top` hangs on rows of bones of its own, `across` of them side by side with `steps` bones each, and swings.
        `on`: the bone that they hang on: Hips, Spine, Chest, Neck, Head, LeftUpperLeg or RightUpperLeg. `stiff`: 8 a scarf, 30 a coat, 60 thick leather.
        `thick`: how far it stays from the body, in metres. `legs`: which rows hang on the thighs instead and go along with them, so that knees don't come through: 0 none, 0.9 all but the ones in the middle."""
        rows, cols = net.pos.shape[:2]; whole = net.whole(net.pos); first = len(s.chains); e = (1 - top) / steps; js = top + e * .35 + (1 - top - e * .35) * np.arange(steps + 1) / steps
        at = [0.5] if across == 1 else np.arange(across) / (across if net.closed else across - 1)
        for u in at:
            q = net.at(net.pos, js, np.full(steps + 1, u if net.closed else min(u, .9999))) if across > 1 else net.at(net.pos, js, np.zeros(steps + 1) + 1e-6) * .5 + net.at(net.pos, js, np.full(steps + 1, .5)) * .5
            far = abs(q[0, 0]) / (np.abs(net.pos[..., 0]).max() + 1e-9); far = 1.0 if not net.closed and q[0, 2] > 0 and across > 1 else far
            # What goes along with a leg has to keep up with its steps.
            leg = far > 1 - legs; s.chains.append(dict(parent=on if not leg else "LeftUpperLeg" if q[0, 0] > 0 else "RightUpperLeg", points=np.round(q, 4).tolist(), stiff=min(stiff * 5, 400) if leg else stiff, thick=thick))
        if len(s.chains) > 24: raise SystemExit("more than 24 rows of bones swing: use a smaller across")
        v, u = np.meshgrid(np.linspace(0, 1, rows), np.arange(cols) / (cols if net.closed else max(cols - 1, 1)), indexing="ij"); x = (v - js[0]) / (js[1] - js[0]); own = smooth(-.5, .25, x)
        out = {b: a * (1 - own) for b, a in w.items()}
        y = np.clip(x - .5, 0, steps - 1); j = np.minimum(y.astype(int), steps - 1); g = smooth(0, 1, y - j)
        k = np.zeros_like(u) if across == 1 else u * (across if net.closed else across - 1); i = np.minimum(k.astype(int), across - 1); f = k - i
        for di, a in ((0, 1 - f), (1, f)):
            c = (i + di) % across if net.closed else np.minimum(i + di, across - 1)
            for dj, b in ((0, 1 - g), (1, g)):
                r = np.minimum(j + dj, steps - 1)
                for n in np.unique(c * steps + r):
                    here = (c * steps + r) == n; name = f"Swing{first + n // steps}_{n % steps + 1}"; out[name] = out.get(name, np.zeros_like(u)) + here * a * b * own
        return out
    def trim(s, net, points, **more):
        """The same as detail, in the third colour."""
        s.draw("third", net, points, **more)
    def fade(s, net, v0, v1, strength=1.0, colour="detail"):
        """The cloth goes softly over into another colour, from nothing at v0 to all of it at v1."""
        x0, y0, x1, y1 = s.region(net.r); a = s.second if colour == "detail" else s.third; k = smooth(v0, v1, np.linspace(0, 1, y1 - y0))[:, None] * strength; b = a[y0:y1, x0:x1]; np.maximum(b, k, out=b)
    def pocket(s, net, u0, u1, v0, v1, high=.012, steps=(7, 8), line=True):
        """A flat thing that lies on a net and stands off by `high` metres: a pocket, a flap, a patch or a plate."""
        a, b = steps; ring = lambda n, p, q: np.concatenate([[p, p], np.linspace(p, q, n), [q, q]]); k = lambda n: np.array([-.15, .8] + [1.] * n + [.8, -.15])
        V, U = np.meshgrid(ring(b, v0, v1), ring(a, u0, u1), indexing="ij"); H = np.minimum(k(b)[:, None], k(a)[None]) * high; N = net.at(net.nor, V, U); N /= np.linalg.norm(N, axis=-1, keepdims=True); P = net.at(net.pos, V, U) + N * H[..., None]
        n = Net(P, False).normals(); n = -n if (n * N).sum() < 0 else n; r = net.r
        if u0 < 0 or u1 > 1: raise SystemExit("a pocket can't lie across the front seam, where u goes from 1 to 0. Use two halves, or turn it aside")
        s.keep(P, n, np.stack([r[0] + U * (r[2] - r[0]), r[1] + V * (r[3] - r[1])], -1), {k: net.at(x[..., None], V, U)[..., 0] for k, x in net.w.items()})
        # A little inside, or the walls around it would be all black.
        a, b = .0026 / (r[2] - r[0]), .0026 / (r[3] - r[1])
        if line: s.line(net, [(u0 + a, v0 + b), (u1 - a, v0 + b), (u1 - a, v1 - b), (u0 + a, v1 - b), (u0 + a, v0 + b)], wide=.0022)
    def draw(s, where, net, points, wide=.0016, strength=1.0, dashed=0.0, fill=False):
        r = net.r if isinstance(net, Net) else net; q = np.array([((r[0] + u * (r[2] - r[0])) * s.n, (r[1] + v * (r[3] - r[1])) * s.n) for u, v in points]); a = getattr(s, where); half = max(.5, wide * s.n / 2)
        low, high = np.maximum(np.floor(q.min(0) - half - 2), 0).astype(int), np.minimum(np.ceil(q.max(0) + half + 2), s.n).astype(int); X, Y = np.meshgrid(np.arange(low[0], high[0]) + .5, np.arange(low[1], high[1]) + .5); m = np.zeros(X.shape)
        if not m.size: return
        if fill:
            within = np.zeros(X.shape, bool)
            for (ax, ay), (bx, by) in zip(q, np.roll(q, -1, 0)):
                if ay != by: within ^= ((ay > Y) != (by > Y)) & (X < (bx - ax) * (Y - ay) / (by - ay) + ax)
            m[within] = strength
        gone = 0.0
        for p, t in zip(q[:-1], q[1:]):
            d = t - p; long = math.hypot(*d)
            if long < 1e-6: continue
            f = ((X - p[0]) * d[0] + (Y - p[1]) * d[1]) / long ** 2; g = np.clip(f, 0, 1); far = np.hypot(X - p[0] - g * d[0], Y - p[1] - g * d[1]); k = np.clip(half + .5 - far, 0, 1) * strength
            if dashed: k = k * (((gone + g * long) / (dashed * s.n)) % 1 < .6)
            m = np.maximum(m, k); gone += long
        b = a[low[1]:high[1], low[0]:high[0]]; np.maximum(b, m, out=b)
    def line(s, net, points, **more):
        """A line of ink through points (u, v) of a net, for seams and edges."""
        s.draw("ink", net, points, **more)
    def detail(s, net, points, **more):
        """The same in the second colour: stitches with dashed=.005, prints with fill=True."""
        s.draw("second", net, points, **more)
    def save(s):
        """Writes piece.glb, masks.png and piece.json into the folder of the piece."""
        total = sum(len(p[5]) for p in s.parts)
        if not s.parts: raise SystemExit("the piece is empty: add nets with sew")
        if total > MOST: raise SystemExit(f"the piece has {total} triangles, and {MOST} is the limit. Use fewer rows and columns")
        os.makedirs(OUT, exist_ok=True); blob, views, acc, prims, mats = b"", [], [], [], []
        joints = sorted({b for p in s.parts for b, w in p[4].items() if np.max(w) > 0})
        def put(a, kind, comp, target=34962, **more):
            nonlocal blob
            blob += b"\0" * (-len(blob) % 4); views.append(dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes, target=target)); blob += a.tobytes(); acc.append(dict(bufferView=len(views) - 1, componentType=comp, count=len(a), type=kind, **more)); return len(acc) - 1
        for name in ("cloth", "lining"):
            some = [p for p in s.parts if p[0] == name]
            if not some: continue
            pos, nor, uv = [np.concatenate([p[i] for p in some]).astype("<f4") for i in (1, 2, 3)]; W = np.concatenate([np.stack([p[4].get(j, np.zeros(len(p[1]))) for j in joints], 1) for p in some]); first = np.cumsum([0] + [len(p[1]) for p in some]); f = np.concatenate([p[5] + k for p, k in zip(some, first)])
            W = np.pad(W, ((0, 0), (0, max(0, 4 - W.shape[1])))); order = np.argsort(-W, 1)[:, :4]; share = np.take_along_axis(W, order, 1); share = share / share.sum(1, keepdims=True); share = np.round(share * 255).astype(int); share[:, 0] += 255 - share.sum(1); order = np.where(share > 0, order, 0)
            if not (np.isfinite(pos).all() and np.isfinite(nor).all()): raise SystemExit("some points are not numbers")
            at = dict(POSITION=put(pos, "VEC3", 5126, min=pos.min(0).tolist(), max=pos.max(0).tolist()), NORMAL=put(nor, "VEC3", 5126), TEXCOORD_0=put(uv, "VEC2", 5126), JOINTS_0=put(order.astype("u1"), "VEC4", 5121), WEIGHTS_0=put(share.astype("u1"), "VEC4", 5121, normalized=True))
            mats.append(dict(name=name)); prims.append(dict(attributes=at, indices=put(f.astype("<u4").ravel(), "SCALAR", 5125, 34963), material=len(mats) - 1))
        doc = dict(asset=dict(version="2.0", generator="Railshot clothes"), scene=0, scenes=[dict(nodes=[0] + list(range(1, len(joints) + 1)))], nodes=[dict(mesh=0, skin=0, name="piece")] + [dict(name=j) for j in joints], meshes=[dict(primitives=prims)], materials=mats, skins=[dict(joints=list(range(1, len(joints) + 1)))], accessors=acc, bufferViews=views, buffers=[dict(byteLength=len(blob))])
        j = json.dumps(doc, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4); blob += b"\0" * (-len(blob) % 4); doc["buffers"][0]["byteLength"] = len(blob)
        with open(os.path.join(OUT, "piece.glb"), "wb") as o: o.write(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(blob)) + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
        im = (np.stack([s.ink, s.shade, s.second, 1 - s.third], -1).clip(0, 1) * 255).round().astype(np.uint8); raw = b"".join(b"\0" + r.tobytes() for r in im); part = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
        with open(os.path.join(OUT, "masks.png"), "wb") as o: o.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", s.n, s.n, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(raw, 9)) + part(b"IEND", b""))
        with open(os.path.join(OUT, "piece.json"), "w", encoding="utf-8") as o: json.dump(dict(s.info, **({"swing": s.chains} if s.chains else {})), o, indent=2, ensure_ascii=False)
        print(f"made {total} triangles")
