"""Frost Bloom: ice that grew around silver, and the flowers that bloom in it."""
from kit import *
PAINTS = paints("#7fb4dc", "#24488c", "#c9d4e0", "#1c2a44", "#dfeefa", "#bfe8ff", "#2a3350", dict(main="ice", second="ice", accent="ice", leather="wrap"))

def crystal(s, x0, y0, x1, y1, w, z, high, slot="main", r=None):
    """A six-sided crystal with a long point, seen from the side."""
    a, b = np.array([x0, y0], float), np.array([x1, y1], float); d = b - a; l = np.linalg.norm(d); d /= l; n = np.array([-d[1], d[0]]); P = lambda t, k: tuple(a + d * l * t + n * w * k)
    o = [P(0, -.62), P(.06, -1), P(.7, -.92), P(1, .12), P(.78, 1), P(.05, .96), P(0, .6)]; s.plate(o, [(0, max(0, z - high), slot), (0, z + high * .25, slot), (w * .62, z + high, slot)], tight=.001)
def cluster(s, x, y, way, n, size, z, seed=1, spread=.9, slots=("main", "accent", "main", "second")):
    """A bundle of them that grows out of one place."""
    r = np.random.default_rng(seed)
    for i in sorted(range(n), key=lambda i: -abs(i - n / 2)):
        a = math.radians(way) + (i - (n - 1) / 2) * spread / max(1, n - 1) + r.normal(0, .05); l = size * (1 - .45 * abs(i - (n - 1) / 2) / n * 2) * r.uniform(.8, 1.15); crystal(s, x, y, x + math.cos(a) * l, y + math.sin(a) * l, size * .085 * r.uniform(.8, 1.3), z + .25 * (1 - abs(i - n / 2) / n), .5, slots[i % len(slots)])
def petal(s, at, a, l, w, lift, slot="accent", curl=.5, z=0, m=7):
    """A petal that rises from the middle and bends back."""
    rows = []; c, q = math.cos(a), math.sin(a)
    for t in np.linspace(0, 1, 8):
        half = w * math.sin(math.pi * min(1, t * .92 + .07)) ** .75 * (1 if t < .97 else .1); up = lift * math.sin(t * math.pi * .62) - curl * t ** 3
        rows.append([(at[0] + c * l * t - q * half * k, at[1] + q * l * t + c * half * k, at[2] + z + up - .32 * half * (1 - k * k) + .05 * (k == 0)) for k in np.linspace(-1, 1, m)])
    P = np.array(rows); s.grid(P[:, ::-1], slot); s.grid(P - [0, 0, .09], slot)
def flower(s, x, y, z, r, n=6, slot="accent", second="main", heart="glow", turn=0.0):
    for i in range(n): petal(s, (x, y, z), turn + math.tau * (i + .5) / n, r, r * .30, r * .25, second, r * .22)
    for i in range(n): petal(s, (x, y, z + .06 * r), turn + math.tau * i / n, r * .74, r * .24, r * .42, slot, r * .1)
    for i in range(n * 2): a = turn + math.tau * i / (n * 2); s.tube([(x, y, z + .1 * r), (x + math.cos(a) * r * .17, y + math.sin(a) * r * .17, z + r * .42)], r * .022, "metal", 3); s.ball((x + math.cos(a) * r * .17, y + math.sin(a) * r * .17, z + r * .44), r * .05, heart, 4)
    s.ball((x, y, z + .18 * r), r * .15, heart, 14)
def vine(s, p, z, r=.13, slot="metal", leaves=0, seed=1, size=.8):
    """Silver that winds over a surface, with leaves."""
    q = line([(*a, "s") for a in p], closed=False, fine=.35); t = np.linspace(0, 1, len(q)); s.tube([(*a, z + .08 * math.sin(k * 20)) for a, k in zip(q, t)], r * (1 - .7 * t), slot, 6); g = np.random.default_rng(seed)
    for i in range(leaves):
        j = int((i + .7) / (leaves + .5) * (len(q) - 2)); d = q[j + 1] - q[j]; a = math.atan2(d[1], d[0]) + (.8 if i % 2 else -.8); petal(s, (*q[j], z), a, size * g.uniform(.8, 1.2), size * .24, size * .16, slot, .05, m=3)
def slab(s, o, z, high=.55, wide=.8, slot="main", name=None, edge="metal", holes=()):
    """A thick plate of ice in a thin silver setting."""
    s.plate(o, [(0, max(0, z - .9), slot), (0, z - .12, edge), (0, z + .04, edge), (.06, z + .1, edge), (.15, z + .1, edge), (.2, z + .02, slot), (.2 + wide * .5, z + high * .62, slot), (.2 + wide, z + high, slot)], holes=holes, region=name, tight=.015)

def rifle():
    import kit
    s = Sculpt(); kit.rifle(s, frame="metal", trim="metal", coils=False); kit.port(s, 1.3, "metal", "metal", "metal"); kit.scope(s, "metal", "metal"); kit.wrap(s, wire="metal", slot="leather"); kit.case(s, "dark", "metal", "metal")
    hole = G.Polygon(line(PORT)).buffer(.42)
    slab(s, [(-12.0, 9.2), (-8.4, 11.4), (-1, 10.9), (6, 11.5), (15, 11.0), (24.4, 9.4), (20.8, 7.4), (15.8, 6.0), (9.4, 6.6), (3.4, 5.0), (-4, 4.4), (-9.0, 5.4)], 1.5, .5, .9, "second", "leaf", holes=[hole])
    flower(s, -3.9, 7.7, 1.7, 3.1); flower(s, 1.1, 5.9, 1.75, 1.35, 5, turn=.4); vine(s, [(-3, 7.4), (0, 9.6), (3.4, 10.4), (8, 10.0), (12, 10.3), (16.2, 9.1)], 2.08, .14, leaves=7); vine(s, [(-5, 6.9), (-8, 6.6), (-9.8, 8.2), (-9.0, 9.9), (-7.6, 9.4)], 2.05, .12, leaves=4, seed=3)
    # Ice along the barrel, in long crystals that lie over each other.
    s.plate([(16, 3.4), (17.4, 10.2, .4), (31, 9.9, .4), (43, 8.9), (41, 6.9), (30, 4.6, .4)], rnd(0, 1.15, .3, "dark", 3))
    for a in ((17, 10.0, 41, 10.6, 1.15, 1.5, .7, "main"), (16.4, 4.6, 40, 5.4, 1.25, 1.45, .75, "main"), (15.6, 7.6, 46.5, 7.8, 1.45, 1.9, .9, "main"), (20, 9.0, 34, 11.9, .7, 1.75, .5, "accent"), (19, 6.1, 36, 6.0, .75, 2.15, .5, "accent"), (22, 4.2, 33.4, 1.4, .8, 1.3, .6, "second"), (19.4, 3.8, 27.4, .2, .7, 1.1, .6, "main")): crystal(s, *a)
    s.plate([(14.4, 10.6, .3), (17.2, 10.9, .3), (18.6, 7.6, .4), (17.2, 3.4, .3), (15.0, 2.9, .3), (15.6, 7.0, .5)], rnd(1.4, 2.75, .2, "metal", 3, more=[(.2, 0, "metal"), (.25, -.12, "second")]), region="clasp"); flower(s, 16.9, 7.1, 2.55, 1.5, 5)
    vine(s, [(18, 7.4), (23, 8.5), (28, 7.3), (33, 8.2), (39, 7.7)], 2.72, .12, leaves=8, seed=5, size=.9)
    # A bud of ice that opens around the muzzle.
    for y, z, t in ((1, 0, 0), (.5, .87, 1), (-.5, .87, 2), (-1, 0, 3)):
        rows = []; u = np.array([0, y, z], float); u /= np.linalg.norm(u); v = np.cross([1, 0, 0], u)
        for x, r, w in ((48.5, 1.45, .55), (50, 2.1, 1.0), (52, 2.75, 1.25), (54.5, 3.1, 1.1), (57, 3.5, .62), (58.8, 4.1, .05)): rows.append([np.array([x, 7.9, 0]) + u * (r - .25 * k * k * w) + v * w * k for k in np.linspace(-1, 1, 7)])
        P = np.array(rows); half = P[..., 2] >= -1e-3; P[..., 2] = np.maximum(P[..., 2], 0); s.grid(P, "accent"); s.grid((P - u * .16)[:, ::-1] * [1, 1, 1], "main")
    # The stock: an open silver frame that ice has grown over.
    s.plate([(-9, 10.2, .4), (-29, 10.4, .8), (-30.6, 1, 1.5), (-28.6, -4.4, .8), (-25.2, -3.6, .8), (-22.2, 3.0, 2), (-9, 5.0, .5)], rnd(0, 1.15, .35, "metal", 4, more=[(.3, 0, "metal"), (.35, -.08, "dark"), (.6, -.08, "dark"), (.64, 0, "metal")]), holes=[[(-11.6, 8.3, .6), (-25.8, 8.5, .8), (-26.8, 2.6, .8), (-24.8, 2.4, .8), (-21.6, 5.4, 1.2), (-11.6, 6.6, .6)]], region="stock")
    s.plate([(-11.2, 8.6), (-26.2, 8.8), (-27.2, 2.2), (-24.6, 2.0), (-21.4, 5.1), (-11.2, 6.3)], [(0, .2, "second"), (0, .5, "second")])
    cluster(s, -24.4, 5.4, 158, 6, 9.5, 1.15, 4, 1.15); cluster(s, -26.5, -1.5, 232, 5, 7.5, 1.1, 7, 1.0); cluster(s, -18, 9.6, 105, 4, 4.6, .8, 9, .9); flower(s, -22.6, 6.4, 1.25, 2.9, 6, turn=.3); vine(s, [(-20.4, 6.8), (-16.6, 7.9), (-13.4, 7.0), (-10.2, 8.2)], 1.3, .15, leaves=5, seed=8, size=1.0)
    cluster(s, .6, 12.0, 90, 2, 2.6, .5, 3, 1.5); s.plate([(-7.0, -4.6), (-2, -5.3), (-.2, -4.8), (-1.2, -7.0), (-5.4, -7.6)], rnd(0, 1.45, .3, "metal", 4, more=[(.2, 0, "metal"), (.25, -.12, "second")]), region="cap"); cluster(s, -5.4, 4.3, 200, 3, 5.2, .7, 2, .7)
    s.now = "magazine"; cluster(s, 16.2, -7.0, 292, 5, 8.0, 1.0, 12, .75); cluster(s, 14.9, -1.0, 285, 3, 6.0, 1.05, 14, .4); s.now = "body"; return s

def pistol():
    import kit
    s = Sculpt(); kit.pistol(s, frame="metal", slide="dark", trim="metal"); kit.sights(s, "metal", base=8.8); kit.clip(s); kit.wrap(s, 4.3, 9.6, wires=6, wire="metal"); s.now = "action"
    slab(s, [(-7.0, 6.1), (-7.6, 8.9), (-3, 9.0), (1.7, 8.8), (1.5, 7.2), (6.3, 7.0), (6.5, 8.8), (12, 8.8), (14.4, 7.6), (12.6, 6.0)], 1.18, .28, .45, "second", "leaf")
    flower(s, -2.9, 7.45, 1.34, 1.6); vine(s, [(-1.6, 6.9), (1.2, 6.6), (4, 6.5), (7, 6.9), (9.4, 7.9)], 1.5, .075, leaves=6, size=.5)
    for a in ((7.4, 7.9, 17.6, 8.5, .55, 1.3, .45, "main"), (7.0, 6.8, 18.6, 7.0, .6, 1.5, .5, "accent"), (-4.6, 8.5, -10.4, 10.4, .45, .9, .4, "main"), (-5.0, 7.5, -9.6, 7.6, .45, 1.0, .4, "accent")): crystal(s, *a)
    s.now = "body"
    for a in ((5.8, 5.0, 16.6, 4.6, .75, 1.15, .5, "main"), (6.6, 4.3, 13.2, 2.4, .55, 1.0, .45, "second"), (-3.8, 4.7, -9.0, 3.6, .55, .7, .5, "main")): crystal(s, *a)
    vine(s, [(-5, 5.4), (-1, 5.0), (3, 5.4), (6.6, 5.0)], 1.3, .07, leaves=5, size=.45, seed=4); flower(s, 6.4, 4.8, 1.25, .95, 5)
    s.now = "magazine"; s.plate([(-6.9, -5.0), (-5.0, -5.3), (-2, -5.7), (.2, -5.3), (-.6, -7.0), (-4.9, -7.8)], rnd(0, 1.48, .3, "metal", 4, more=[(.16, 0, "metal"), (.2, -.1, "second")]), region="cap"); cluster(s, -5.0, -6.6, 228, 3, 3.0, .6, 5, .8); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s, ring="metal", trim="metal")
    s.plate([(4.0, 1.7), (9, 2.9), (15, 3.9), (26.8, 8.0), (21.6, 2.4), (16, -1.0), (10.4, -2.6), (6.6, -2.0), (4.0, -1.5)], facet(0, .06, 1.5, .5, "main"), region="blade", tight=.001)
    crystal(s, 4.4, .6, 22.6, 5.0, .8, .62, .34, "accent"); crystal(s, 4.6, 2.4, 16.8, 6.8, .75, .42, .4, "second"); crystal(s, 4.8, -1.4, 14.6, -2.6, .7, .4, .4, "main"); crystal(s, 5, 2.8, 11.4, 7.2, .55, .3, .35, "accent"); crystal(s, 4.8, -1.8, 9.4, -5.0, .55, .3, .35, "second")
    s.plate([(2.8, 3.0), (4.4, 2.2), (5.2, .2), (4.6, -1.8), (2.8, -3.4), (3.5, -1.2), (3.5, 1.4)], rnd(0, 1.1, .25, "metal", 4), region="guard"); flower(s, 5.0, .1, .95, 2.0); vine(s, [(6.4, .7), (9.4, 1.2), (12, 2.9), (15.6, 3.4)], .98, .075, leaves=5, size=.55)
    cluster(s, -8.9, -.1, 180, 4, 4.2, .4, 6, 1.3); return s

def frosted(sculpt, k=1.0, seed=3):
    """Ferns of white frost that grow in from the edges of the ice."""
    p = Pen(sculpt, seed)
    def fern(x, y, a, l, w):
        d = np.array([math.cos(a), math.sin(a)]); q = np.array([x, y]); p.line([tuple(q), tuple(q + d * l)], w)
        for t in np.arange(.1, .95, .09):
            for e in (.95, -.95): b = a + e; c = q + d * l * t; m = l * .45 * (1 - t * .85); p.line([tuple(c), (c[0] + math.cos(b) * m, c[1] + math.sin(b) * m)], w * .75)
    for n in [n for n in p.regions if n in ("leaf", "cap", "blade")]:
        p.on(n, .22 * k); g = G.Polygon(line(p.regions[n])) if not isinstance(p.regions[n], G.base.BaseGeometry) else p.regions[n]; e = g.exterior; m = g.representative_point()
        for i in range(int(e.length / (3.4 * k))):
            q = e.interpolate((i + p.r.uniform(.2, .8)) * 3.4 * k); fern(q.x, q.y, math.atan2(m.y - q.y, m.x - q.x) + p.r.uniform(-.6, .6), p.r.uniform(1.6, 2.9) * k, .075 * k)
        p.put(0)
    return p.done()
def art_rifle(): return frosted(rifle())
def art_pistol(): return frosted(pistol(), .6)
def art_knife(): return frosted(knife(), .7)
