"""Jade Serpent: a serpent of jade with a golden crest, wound through the weapon until it opens its jaws at the muzzle."""
from kit import *
from frost import slab
PAINTS = paints("#0d6f4e", "#07382e", "#b07c30", "#10211b", "#e0ac4a", "#8dffb8", "#16281f", dict(main="jade", second="jade", metal="gold", leather="wrap"))

def body(path, r, a0=0.0, a1=math.pi, n=11, flat=1.0, floor=0.0):
    """The net of a round body along a path, from its back over the side that is seen to its belly."""
    p = np.asarray(path, float); r = np.broadcast_to(r, len(p)); t = np.gradient(p, axis=0); t[:, 2] *= .3; t /= np.linalg.norm(t, axis=1)[:, None]; up = np.stack([-t[:, 1], t[:, 0], 0 * t[:, 0]], -1); up /= np.linalg.norm(up, axis=1)[:, None]
    flip = np.sign(np.cumsum(np.ones(len(p)))) ; a = np.linspace(a0, a1, n); P = p[:, None] + up[:, None] * (r * flip)[:, None, None] * np.cos(a)[None, :, None] + np.array([0, 0, 1.]) * (r[:, None] * np.sin(a) * flat)[..., None]
    P[..., 2] = np.maximum(P[..., 2], floor); return P
def face(s, P, slot, out=None):
    """A net that looks away from its middle, whichever way it was drawn."""
    n = np.cross(P[1:, :-1] - P[:-1, :-1], P[:-1, 1:] - P[:-1, :-1]); o = P[:-1, :-1] - P.mean(1)[:-1, None] if out is None else np.asarray(out, float); s.grid(P if (n * o).sum() < 0 else P[:, ::-1], slot)
def scales(s, P, rows, cols, lift, slot="main", v0=0.0, v1=1.0, every=None):
    """Scales that lie over each other on a net, their tips towards its end. Each has a ridge."""
    R, C = P.shape[:2]; mid = P.mean(1)
    def at(u, v):
        u = np.clip(u, 0, .9999) * (R - 1); v = np.clip(v, 0, .9999) * (C - 1); i, j = int(u), int(v); a, b = u - i, v - j
        return P[i, j] * (1 - a) * (1 - b) + P[i + 1, j] * a * (1 - b) + P[i, j + 1] * (1 - a) * b + P[i + 1, j + 1] * a * b
    V, F, S = [], [], []; du, dv = 1 / rows, (v1 - v0) / cols
    for i in range(rows):
        for j in range(cols + (i % 2)):
            u, v = (i + .5) * du, v0 + (j + (.5 if i % 2 == 0 else 0)) * dv; cl = lambda x: min(v1, max(v0, x))
            q = [at(u - .55 * du, v), at(u + .1 * du, cl(v - .56 * dv)), at(u + .95 * du, v), at(u + .1 * du, cl(v + .56 * dv)), at(u + .1 * du, v)]
            n = np.cross(q[2] - q[0], q[3] - q[1]); l = np.linalg.norm(n)
            if l < 1e-7: continue
            n /= l; k = min(R - 1, int(u * (R - 1)))
            if n @ (q[4] - mid[k]) < 0: n = -n
            q = [p + n * lift * h for p, h in zip(q, (.05, .35, 1.05, .35, 1.0))]; f = [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)]
            if np.cross(q[1] - q[0], q[4] - q[0]) @ n < 0: f = [(a, c, b) for a, b, c in f]
            V += q; F += [tuple(x + len(V) - 5 for x in t) for t in f]; S += [SLOTS.index(every(i, j) if every else slot)] * 4
    s.add(np.array(V), np.array(F), np.array(S))
def snake(s, pts, r0, r1, each=.95, cols=5, z=None, flat=.8, slot="main", under="second", belly=True, grow=.06):
    """A whole serpent without its head: (x, y, z) from the head to the tail."""
    xy = line([(x, y, "s") for x, y, _ in pts], closed=False, fine=.12); d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(xy, axis=0), axis=1))]; k = np.r_[0, np.cumsum([math.dist(a[:2], b[:2]) for a, b in zip(pts, pts[1:])])]
    n = max(8, int(d[-1] / .38)); t = np.linspace(0, 1, n); p = np.stack([np.interp(t * d[-1], d, xy[:, 0]), np.interp(t * d[-1], d, xy[:, 1]), np.interp(t, k / k[-1], [q[2] for q in pts])], -1); r = r0 + (r1 - r0) * t ** 1.4; r[-4:] *= (.9, .7, .45, .1)
    P = body(p, r, -.12 * math.pi, 1.12 * math.pi, 11, flat); face(s, P, under, (0, 0, 1)); scales(s, P, int(d[-1] / each), cols, .13 * r0, slot, .1, .9)
    return P

def loft(rows, m=15, power=.8):
    """A head or a jaw from (x, top, bottom, half its width)."""
    rows = np.array(rows, float); x = np.linspace(0, len(rows) - 1, (len(rows) - 1) * 3 + 1); i = np.minimum(x.astype(int), len(rows) - 2); f = x - i; g = np.gradient(rows, axis=0); h = lambda a, b, c, d, t: a * (2 * t ** 3 - 3 * t ** 2 + 1) + c * (t ** 3 - 2 * t ** 2 + t) + b * (3 * t ** 2 - 2 * t ** 3) + d * (t ** 3 - t ** 2)
    q = np.array([h(rows[a], rows[a + 1], g[a], g[a + 1], b) for a, b in zip(i, f)]); a = np.linspace(0, math.pi, m); c = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .85
    return np.stack([np.repeat(q[:, :1], m, 1), (q[:, 1:2] + q[:, 2:3]) / 2 + (q[:, 1:2] - q[:, 2:3]) / 2 * c, np.maximum(0, q[:, 3:4]) * np.sin(a) ** power], -1)
def head(s, x, y, k=1.0, upper=True, lower=True, neck=True, turn=0.0, teeth=True):
    """The head of the serpent with its jaws apart. (x, y) is where they meet."""
    co, si = math.cos(math.radians(turn)), math.sin(math.radians(turn)); M = lambda p: (np.asarray(p, float) @ np.array([[co, si, 0], [-si, co, 0], [0, 0, 1]])) * k + [x, y, 0]
    def horn(p, r, slot, m=8): s.tube([tuple(M(q)) for q in p], np.linspace(r, .02, len(p)) * k, slot, m)
    def bend(a, b, c, n=9): return [tuple(np.array(a) * (1 - t) ** 2 + 2 * np.array(b) * t * (1 - t) + np.array(c) * t * t) for t in np.linspace(0, 1, n)]
    if upper:
        P = loft([(-7, 2.5, -.3, 2.4), (-4, 3.0, .0, 2.75), (-1, 3.6, .5, 3.05), (2, 3.5, 1.0, 2.8), (5, 3.1, 1.15, 2.35), (8, 2.9, .95, 2.05), (10.5, 3.05, .75, 1.95), (12.3, 2.5, .6, 1.25), (13.0, 1.6, .8, .3)])
        face(s, M(P), "main"); scales(s, M(P[:16][::-1]), 9, 5, .22 * k, "main", .06, .72)
        lip = P[4:, 11]; s.tube([tuple(M(q * [1, 1, 1.02])) for q in lip], .17 * k, "accent", 7)
        # A brow like a blade, the eye under it, a nostril, and plates along the nose.
        horn(bend((6.6, 2.35, 1.95), (1.5, 3.2, 3.2), (-5.4, 4.6, 3.3)), .5, "accent"); horn(bend((4.6, 1.5, 2.3), (1, 1.2, 3.1), (-3.0, 1.9, 3.5)), .24, "accent")
        s.ball(tuple(M((1.7, 2.15, 2.55))), .62 * k, "glow", 16); horn([(1.95, 2.75, 3.05), (1.95, 2.1, 3.2), (1.95, 1.5, 3.0)], .13, "dark", 6); s.ring(tuple(M((1.7, 2.15, 2.66))), .68 * k, .12 * k, "accent")
        s.ball(tuple(M((11.1, 2.3, 1.62))), .26 * k, "dark", 10); s.ring(tuple(M((11.1, 2.3, 1.74))), .3 * k, .07 * k, "accent")
        for i in range(5): horn([(9.6 - i * 2.0, 2.55 + i * .13, 0), (9.0 - i * 2.0, 3.05 + i * .3, 0), (7.6 - i * 2.05, 3.5 + i * .55, 0)], .34 + .05 * i, "accent", 8)
        if teeth:
            for a, l, w in ((10.9, 2.1, .3), (9.6, .9, .2), (8.4, .75, .18), (7.2, .65, .17), (6.0, .6, .16)): horn([(a, 1.05, 1.6), (a + .1, .95 - l * .55, 1.65), (a - .3, .9 - l, 1.5)], w, "accent", 7)
        # Horns that sweep back, and a frill behind them.
        horn(bend((-2.6, 3.4, 1.7), (-7.5, 4.3, 2.6), (-12.5, 7.4, 2.3), 13), .62, "accent", 10); horn(bend((-3.6, 2.3, 2.5), (-7.5, 2.4, 3.6), (-11.0, 4.2, 3.5), 11), .42, "accent", 9)
        for a, b, c in (((-3.4, 1.6), (-10.6, 2.2), (-5.0, .2)), ((-3.6, .5), (-10.0, -.3), (-5.2, -.9)), ((-3.8, -.6), (-9.0, -2.6), (-5.0, -1.8))):
            o = [tuple(M((*q, 0))[:2]) for q in (a, ((a[0] + b[0]) / 2, a[1] * .6 + b[1] * .4 + .5), b, c)]; s.plate(o, facet(1.6 * k, 2.3 * k, .55 * k, .45 * k, "second", "accent", .12 * k), tight=.001)
    if lower:
        P = loft([(-7, .3, -2.5, 2.4), (-3, .0, -2.7, 2.6), (0, -.6, -2.9, 2.45), (4, -1.55, -3.5, 2.1), (8, -2.35, -4.2, 1.75), (11, -2.75, -4.5, 1.25), (12.3, -2.95, -4.0, .25)]); face(s, M(P), "main"); scales(s, M(P[:9][::-1]), 6, 4, .2 * k, "main", .3, .85)
        s.tube([tuple(M(q * [1, 1, 1.02])) for q in P[3:, 4]], .15 * k, "accent", 7)
        if teeth:
            for a, l, w in ((10.4, 1.5, .25), (9.0, .8, .18), (7.6, .7, .17), (6.2, .6, .15)): b = -1.95 - (a - 6) * .2; horn([(a, b - .1, 1.15 + (10 - a) * .06), (a + .1, b + l * .5, 1.25 + (10 - a) * .06), (a - .1, b + l, 1.15)], w, "accent", 7)
        for i in range(4): horn([(6 - i * 2.4, -3.75 + i * .32, 0), (4.6 - i * 2.4, -4.5 + i * .25, 0), (2.4 - i * 2.4, -5.0 + i * .2, 0)], .3, "accent", 7)

def spine(s, x0, x1, n, y, h, back=1.0):
    """Golden blades along the back."""
    for i in range(n): x = x0 + (x1 - x0) * i / max(1, n - 1); e = h * (.75 + .25 * math.sin(i * 1.3 + .6)); s.plate([(x + 1.3, y(x + 1.3) - .5), (x - 1.1, y(x - 1.1) - .5), (x - 1.7 * back, y(x) + e), (x - .1, y(x) + e * .35)], [(0, .0, "accent"), (0, .12, "accent"), (.3, .36, "accent")], tight=.001)

def rifle():
    import kit
    s = Sculpt(); kit.rifle(s, frame="metal", coils=False, muzzle=False); kit.port(s, 1.3, "accent", "metal", "accent"); kit.scope(s, "metal"); kit.wrap(s); kit.case(s, "dark")
    hole = G.Polygon(line(PORT)).buffer(.42)
    slab(s, [(-12.0, 9.2), (-8.4, 11.2), (-1, 10.8), (6, 11.3), (15, 11.0), (18.4, 10.2), (17.2, 7.4), (18.0, 4.4), (15.8, 3.8), (9.4, 5.4), (3.4, 4.7), (-4, 4.2), (-9.0, 5.2)], 1.5, .45, .8, "second", "leaf", "accent", [hole])
    # Its body is what the barrel runs through: scales on the sides, plates on the belly, blades on the back.
    x = np.linspace(41, 16.4, 62); mid = 7.5 + .25 * np.sin((x - 16) * .35); r = np.interp(x, (16, 24, 34, 41), (3.1, 3.3, 2.75, 2.45)); P = body(np.stack([x, mid, 0 * x], -1), r, math.pi, 0, 15, .82); face(s, P, "second", (0, 0, 1)); scales(s, P, 23, 6, .34, "main", .02, .74)
    for i in range(18):
        a = 40.6 - i * 1.36; m = 7.5 + .25 * math.sin((a - 16) * .35); q = np.interp(a, (16, 24, 34, 41), (3.1, 3.3, 2.75, 2.45)); Q = body([(a - .8 * t, m, 0) for t in np.linspace(0, 1.9, 4)], q + np.array([.02, .1, .17, .2]), math.pi, 2 * math.pi, 15, .84)[:, :]; Q = body([(a - .8 * t, m, 0) for t in np.linspace(0, 1.9, 4)], q + np.array([.02, .1, .17, .2]), 0, .3 * math.pi, 7, .84); face(s, Q, "accent", (0, -1, .5))
    top = lambda a: 7.5 + np.interp(a, (16, 24, 34, 41), (3.0, 3.2, 2.7, 2.4)); spine(s, 21.5, 38.5, 8, top, 1.7)
    head(s, 46, 7.9, 1.0)
    s.plate([(14.8, 11.0, .3), (17.6, 11.2, .3), (18.9, 7.6, .8), (17.6, 3.3, .3), (15.0, 2.9, .3), (15.8, 7.0, .8)], rnd(1.4, 3.0, .25, "accent", 4, more=[(.25, 0, "accent"), (.3, -.14, "second")]), region="clasp"); s.ball((17.1, 7.3, 2.9), .62, "glow", 16); s.ring((17.1, 7.3, 3.0), .74, .16)
    # The stock: a golden frame, and the tail that winds out of the receiver into it.
    s.plate([(-9, 10.2, .4), (-29, 10.4, .8), (-30.6, 1, 1.5), (-28.6, -4.4, .8), (-25.2, -3.6, .8), (-20.2, 2.0, 2), (-9, 5.0, .5)], rnd(0, 1.15, .35, "dark", 4, more=[(.2, 0, "accent"), (.4, 0, "accent"), (.45, -.08, "dark")]), holes=[[(-11.6, 8.3, .6), (-25.8, 8.7, .8), (-27.0, 2.2, .8), (-24.8, .8, .8), (-19.6, 4.4, 1.2), (-11.6, 6.4, .6)]], region="stock")
    s.plate([(-11.2, 8.6), (-26.2, 9.0), (-27.4, 1.8), (-24.6, .4), (-19.4, 4.1), (-11.2, 6.1)], [(0, .1, "second"), (0, .3, "second")])
    c = np.array([-22.9, 5.5]); coil = [(c[0] + q * math.cos(a), c[1] + q * math.sin(a) * .95, .9 - .3 * t) for t, a, q in [(t, 1.1 + t * 9.2, 3.5 - 2.9 * t) for t in np.linspace(0, 1, 15)]]
    snake(s, [(16.0, 6.9, 2.2), (12.4, 6.5, 2.5), (7.0, 6.6, 2.6), (2.0, 5.9, 2.5), (-1.6, 7.0, 2.5), (-3.9, 9.3, 2.4), (-6.8, 8.6, 2.2), (-8.0, 6.4, 1.9), (-10.8, 5.9, 1.5), (-14.0, 7.6, 1.2), (-17.6, 8.4, 1.1)] + coil, 1.05, .22, .95, 5)
    for a, b in (((-27.6, 8.4), (-35.5, 11.8)), ((-28.6, 5.0), (-37, 5.8)), ((-28.4, 1.4), (-35.6, -.6)), ((-27.4, -2.0), (-32.6, -5.6))): d = np.array(b) - a; n = np.array([-d[1], d[0]]) / np.linalg.norm(d); s.plate([tuple(np.array(a) + n * .95), tuple(np.array(a) + d * .5 + n * .6 + (0, .4)), b, tuple(np.array(a) + d * .45 - n * .9), tuple(np.array(a) - n * .95)], facet(0, .75, .6, .45, "main", "accent", .12), tight=.001)
    s.plate([(-7.0, -4.6), (-2, -5.3), (-.2, -4.8), (-1.2, -7.0), (-5.4, -7.6)], rnd(0, 1.45, .3, "accent", 4, more=[(.2, 0, "accent"), (.25, -.12, "second")]), region="cap")
    s.now = "magazine"
    for i in range(4): a = -1.6 - i * 2.5; x = 11.0 + i * i * .22 + .1 * i; s.plate([(x + 1.0, a + 1.0), (x - 1.9, a - 1.6), (x + 1.3 + .3 * i, a - 1.3)], facet(0, 1.0, .5, .45, "main", "accent", .1), tight=.001)
    s.now = "body"; return s

def pistol():
    import kit
    s = Sculpt(); kit.pistol(s, frame="dark", slide="dark"); kit.sights(s, base=8.8); kit.clip(s); kit.wrap(s, 4.3, 9.6, wires=6); s.now = "action"
    slab(s, [(-7.0, 6.1), (-7.8, 9.0), (-3, 9.0), (1.7, 8.8), (1.5, 7.2), (6.3, 7.0), (6.5, 8.8), (10, 8.8), (10, 6.0)], 1.18, .25, .45, "second", "leaf", "accent")
    snake(s, [(8.4, 7.9, 1.5), (7.0, 6.6, 1.62), (3.8, 6.35, 1.62), (.8, 6.6, 1.62), (-.8, 8.0, 1.6), (-2.6, 8.3, 1.58), (-3.8, 7.0, 1.56), (-5.3, 6.9, 1.52), (-6.0, 8.0, 1.48), (-5.0, 8.4, 1.45)], .52, .12, .5, 4)
    head(s, 9.0, 7.35, .62, lower=False); s.now = "body"; head(s, 9.0, 7.0, .62, upper=False)
    for o in ([(-4.6, 5.4), (-10.6, 6.3), (-7, 4.6), (-4.4, 4.0)], [(-4.4, 4.6), (-9.0, 3.2), (-4.2, 3.2)]): s.plate(o, facet(0, .95, .45, .4, "main", "accent", .1), tight=.001)
    snake(s, [(8.0, 5.0, 1.0), (5, 5.5, 1.15), (2, 4.9, 1.15), (-1, 5.4, 1.15), (-3.6, 5.0, 1.1)], .42, .1, .45, 4)
    s.now = "magazine"; s.plate([(-6.9, -5.0), (-5.0, -5.3), (-2, -5.7), (.2, -5.3), (-.6, -7.0), (-4.9, -7.8)], rnd(0, 1.48, .3, "accent", 4, more=[(.16, 0, "accent"), (.2, -.1, "second")]), region="cap"); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s)
    s.plate([(6.0, 2.2), (10, 3.2), (15, 4.2), (26.4, 8.4), (21.4, 2.4), (16, -1.2), (10.8, -2.4), (6.6, -1.6)], blade(0, .1, .42, 1.5, "metal", "second"), region="blade", tight=.001)
    s.plate([(7.0, -1.0), (10.8, -1.8), (16, -.5), (21.2, 2.9), (26.4, 8.4), (20.8, 2.0), (16, -1.7), (10.6, -3.1)], [(0, .0, "accent"), (.05, .05, "accent"), (.6, .24, "accent")], tight=.001)
    snake(s, [(7.0, 1.2, .5), (9.6, 2.3, .62), (12.0, 1.4, .62), (14.4, 1.7, .6), (16.6, 3.4, .55), (19.2, 3.9, .5), (22.4, 5.8, .36)], .5, .1, .5, 4); head(s, 4.6, .2, .52)
    for i in range(3): s.plate([(9.0 + i * 2.6, 2.7 + i * .55), (11.2 + i * 2.6, 3.2 + i * .6), (8.4 + i * 2.6, 5.0 + i * .7)], facet(0, .12, .3, .2, "accent"), tight=.001)
    return s

def lines(sculpt, k=1.0):
    """Clouds and waves, inlaid beside the serpent."""
    p = Pen(sculpt, 5)
    for n in [n for n in p.regions if n in ("leaf", "stock", "cap", "blade")]:
        p.on(n, .3 * k); p.edge(.28 * k, .05 * k); p.put(0)
        if n in ("leaf", "blade", "cap"):
            p.on(n, .75 * k); w = .9 * k; x0, y0, x1, y1 = p.q.bounds
            for i, y in enumerate(np.arange(y0 - w, y1 + w, w * .5)):
                for x in np.arange(x0 - w, x1 + w, w * 2): x += w * (i % 2); [p.line([(x + q * math.cos(a), y + q * math.sin(a)) for a in np.linspace(.15, math.pi - .15, 14)], .035 * k) for q in (w * .95, w * .6)]
            p.put(1)
    return p.done()
def art_rifle(): return lines(rifle())
def art_pistol(): return lines(pistol(), .6)
def art_knife(): return lines(knife(), .6)
