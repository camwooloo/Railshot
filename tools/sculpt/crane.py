"""Paper Crane: a weapon folded from one sheet. White paper with red undersides, held by thread and brass, with a crane that looks ahead."""
from kit import *
PAINTS = paints("#efe9dc", "#c23a26", "#b98f45", "#2c2a33", "#c9a14e", "#ff6a4a", "#5a1f1a", dict(main="paper", second="paper", dark="lacquer", metal="gold", leather="wrap"))

def fold(s, points, ridge, z, high, slot="main", thin=.12, name=None, under="second", band=.0):
    """A sheet with one crease: flat slants from its edge up to the line `ridge`, and the red back of the paper as a thin edge."""
    import shapely
    q = G.Polygon(line(points)).buffer(0); r = G.LineString(ridge); far = max(r.distance(G.Point(p)) for p in q.exterior.coords) or 1
    # Cut along the crease, so that it stays sharp.
    f = lambda x, y: high * (1 - np.minimum(1, shapely.distance(shapely.points(np.column_stack([np.ravel(x), np.ravel(y)])), r) / far)).reshape(np.shape(x))
    cut = list(q.difference(r.buffer(.004)).geoms) if hasattr(q.difference(r.buffer(.004)), "geoms") else [q.difference(r.buffer(.004))]
    for p in cut: s.plate(p, [(0, z - thin * 2.2, under), (0, z - thin, slot), (0, z, slot)] + ([(band, z, under), (band + .09, z, slot)] if band else []), field=f, back=0, tight=.001)
    if name: s.regions.append((name, q))
def pleats(s, x0, y0, x1, y1, n, h, z, deep=.35, slot="main"):
    """Paper folded to and fro, as a fan."""
    for i in range(n):
        a, b = i / n, (i + 1) / n; m = (a + b) / 2; P = lambda t, k: (x0 + (x1 - x0) * t + k * .0, y0 + (y1 - y0) * t)
        o = [P(a, 0), P(b, 0), (P(b, 0)[0] + h[0], P(b, 0)[1] + h[1]), (P(a, 0)[0] + h[0], P(a, 0)[1] + h[1])]; A, B = np.array(P(m, 0)), np.array(P(m, 0)) + h
        fold(s, o, [tuple(A), tuple(B)], z, deep, slot if i % 2 == 0 else "second" if n > 9 and i % 4 == 1 else slot)
def stitch(s, path, z, slot="accent", step=.55, long=.34, r=.05):
    """Thread that goes in and out of the paper."""
    p = np.asarray(path, float); d = np.linalg.norm(np.diff(p, axis=0), axis=1); t = np.concatenate([[0], np.cumsum(d)])
    for a in np.arange(.1, t[-1] - long, step):
        q = [np.array([np.interp(v, t, p[:, k]) for k in (0, 1)]) for v in (a, a + long / 2, a + long)]; s.tube([(*q[0], z - .05), (*q[1], z + .06), (*q[2], z - .05)], r, slot, 5)
def crane(s, x, y, k, z, slot="main", flip=1):
    """A small folded crane that flies ahead."""
    P = lambda a, b: (x + a * k * flip, y + b * k)
    fold(s, [P(-3.4, 1.9), P(-.9, .2), P(.4, -.7), P(-.6, -.9)], [P(-3.4, 1.9), P(-.2, -.6)], z, .22 * k, slot)
    fold(s, [P(1.0, -.2), P(3.0, 2.1), P(4.3, 1.5), P(3.1, 1.55), P(1.9, -.6)], [P(1.3, -.3), P(3.05, 1.8)], z, .2 * k, slot)
    fold(s, [P(-1.1, -.9), P(.3, 1.0), P(2.2, -.5), P(.6, -1.7)], [P(.3, 1.0), P(.6, -1.7)], z + .05 * k, .5 * k, slot)
    fold(s, [P(-.6, .1), P(-2.3, 4.4), P(1.7, .2), P(.4, -.9)], [P(-2.3, 4.4), P(.5, -.5)], z + .28 * k, .42 * k, slot, band=.12 * k)

def rifle():
    import kit
    s = Sculpt(); kit.rifle(s, frame="dark", trim="accent", coils=False, muzzle=False); kit.port(s, 1.5, "metal", "metal"); kit.scope(s, "dark", "accent"); kit.wrap(s, wire="accent", slot="leather"); kit.case(s, "dark", "accent", None)
    s.lathe([(.86, 46.8), (1.2, 47), (1.2, 47.5), (.95, 47.7, "dark"), (.95, 54.8, "dark"), (1.15, 55, "accent"), (1.15, 55.8, "accent"), (1.0, 56, "accent"), (.6, 55.9, "dark"), (.6, 52, "dark"), (0, 52)], (0, 7.9, 0), "x", 28, True, slot="accent")
    for i in range(6): s.lathe([(.95, 48.3 + i), (1.08, 48.4 + i), (1.08, 48.7 + i), (.95, 48.8 + i)], (0, 7.9, 0), "x", 24, True, slot="accent")
    # The receiver: one large sheet with a crease along it, open at the port, and a red one that shows below.
    o = [(-11.4, 7.4), (-7.0, 11.3), (4, 11.3), (16.4, 11.3), (22.4, 8.6), (16.8, 6.0), (9.2, 6.7), (2.6, 4.9), (-6.6, 5.0)]; hole = G.Polygon(line(PORT)).buffer(.42, join_style="mitre")
    s.plate([(-12.6, 6.6), (-8.0, 11.0), (17, 11.0), (24.2, 8.0), (17.4, 5.0), (9.4, 6.0), (3.0, 4.2), (-6.8, 4.3)], [(0, .8, "second"), (0, 1.5, "second"), (.05, 1.55, "second")], holes=[hole], region="under")
    import shapely
    ridge = [(-11.4, 7.4), (2.9, 8.5), (10.5, 8.6), (22.4, 8.6)]; q = G.Polygon(o).difference(hole); R = G.LineString(ridge)
    for p in q.difference(R.buffer(.004)).geoms: s.plate(p, [(0, 1.5, "main"), (0, 1.66, "main")], field=lambda x, y: .62 * (1 - np.minimum(1, shapely.distance(shapely.points(np.column_stack([x, y])), R) / 3.6)), tight=.001)
    s.regions.append(("sheet", q)); stitch(s, [(-9.6, 7.0), (-6.0, 5.5), (2.2, 5.5), (6.4, 6.5)], 1.95); stitch(s, [(11.6, 6.9), (16.6, 6.5), (20.6, 8.3)], 1.95)
    crane(s, -3.6, 7.6, .78, 2.14, "second")
    # Wings along the barrel: sheets that lie over each other, each with its own crease.
    s.plate([(16, 3.0), (17.4, 10.6, .4), (30, 10.3, .4), (43, 8.9), (40, 6.9), (30, 4.4, .4)], rnd(0, 1.2, .3, "dark", 3))
    for o, c, z, h in (([(15.2, 9.4), (19.6, 11.9), (33.6, 11.5), (48.6, 12.6), (35.4, 9.3), (25, 8.7)], [(15.2, 9.4), (26, 10.2), (48.6, 12.6)], 1.3, .7), ([(15.4, 7.2), (20.4, 9.9), (32, 9.3), (45.8, 9.2), (34, 7.0), (24.6, 6.0)], [(15.4, 7.2), (26, 8.0), (45.8, 9.2)], 1.62, .7), ([(14.9, 4.8), (20, 7.5), (29.6, 6.7), (42.2, 5.4), (31, 4.4), (22.4, 2.9)], [(14.9, 4.8), (25, 5.3), (42.2, 5.4)], 1.95, .7)): fold(s, o, c, z, h, band=.34)
    for i, (x, y) in enumerate(((21.5, 2.9), (25.0, 3.3), (28.5, 3.7))): fold(s, [(x - 2.2, y + 1.3), (x + 1.4, y + 1.2), (x + 2.6, y - 3.4 + i * .5)], [(x - .4, y + 1.25), (x + 2.6, y - 3.4 + i * .5)], 1.0 + i * .22, .5, "second" if i == 1 else "main")
    s.plate([(16.2, 9.6), (17.6, 10.2), (18.6, 7.2), (17.4, 3.6), (15.6, 2.4), (16.4, 6.4)], rnd(1.4, 2.75, .14, "dark", 3, more=[(.16, 0, "accent"), (.26, 0, "accent"), (.3, -.05, "dark")]), region="clasp"); s.lathe([(.62, 2.5), (.62, 2.95), (.5, 3.05), (.42, 2.95, "glow"), (0, 3.15, "glow")], (17.2, 6.6, 0), n=20, slot="accent")
    # The head of the crane below the muzzle.
    fold(s, [(33, 4.6), (41, 6.2), (49.4, 4.9), (56.4, 1.0), (47.6, 2.9), (41.5, 2.8)], [(33, 4.6), (42, 4.5), (48.4, 3.9), (56.4, 1.0)], .18, .95, band=.2); s.ball((46.7, 4.25, .88), .2, "dark", 12); fold(s, [(49.6, 4.75), (58.4, .2), (49.2, 2.6)], [(49.5, 3.6), (58.4, .2)], .2, .6, "second")
    # The stock: a fan of pleats between two ribs of black lacquer.
    s.plate([(-9, 9.9, .3), (-29.6, 11.9, .3), (-30.0, 10.5, .3), (-9, 8.3, .3)], rnd(0, 1.1, .24, "dark", 4, more=[(.12, 0, "accent"), (.2, 0, "accent"), (.24, -.05, "dark")]), region="rib")
    hub = np.array([-10.2, 7.4]); n = 11
    for i in range(n):
        a0, a1 = [math.radians(168 + 46 * (i + k) / n) for k in (0, 1)]; m = (a0 + a1) / 2; L0, L1 = 21.5 - 2.3 * abs(math.sin(i * 1.3)), 22.6; P = lambda a, l: tuple(hub + l * np.array([math.cos(a), math.sin(a)]))
        fold(s, [P(a0, 2), P(a0, L0), P(m, L1 - .7 * i * .5), P(a1, L0 - .3), P(a1, 2)], [P(m, 1.5), P(m, L1 - .7 * i * .5)], .62, .5, "main" if i % 3 else "second", under="main" if i % 3 == 0 else "second")
    for l in (8.0, 15.5): s.tube([(hub[0] + l * math.cos(a), hub[1] + l * math.sin(a), 1.16) for a in np.radians(np.linspace(168, 214, 24))], .1, "accent", 6)
    s.lathe([(1.5, .4, "dark"), (1.5, 1.5, "dark"), (1.3, 1.7, "accent"), (1.0, 1.7, "accent"), (.9, 1.55, "dark"), (.5, 1.55, "glow"), (0, 1.75, "glow")], (*hub, 0), n=32)
    a = math.radians(214); u = np.array([math.cos(a), math.sin(a)]); w = np.array([-u[1], u[0]]); s.plate([tuple(hub + u * 1 + w * .5), tuple(hub + u * 22 + w * .7), tuple(hub + u * 23.5 - w * .1), tuple(hub + u * 22 - w * .8), tuple(hub + u * 1 - w * .7)], rnd(0, 1.05, .22, "dark", 4, more=[(.12, 0, "accent"), (.2, 0, "accent"), (.24, -.05, "dark")]), region="rib2")
    # A cap for the handle, a charm of paper, and the magazine wrapped in red.
    s.plate([(-7.0, -4.6), (-5.6, -5.0), (-2, -5.4), (-.4, -4.9), (-1.0, -6.8), (-5.6, -7.4)], rnd(0, 1.45, .25, "dark", 4, more=[(.16, 0, "accent"), (.24, 0, "accent"), (.28, -.06, "dark")]), region="cap"); fold(s, [(-9.4, 6.2), (-13.6, 3.2), (-6.6, 3.6), (-5.0, 5.0)], [(-5.8, 5.2), (-13.6, 3.2)], .2, .9, "second")
    s.now = "magazine"
    for i, (o, c) in enumerate((([(9.4, 1.0), (12.0, 1.2), (12.2, -3.6), (10.0, -3.2)], [(10.8, 1.1), (11.1, -3.4)]), ([(9.8, -3.0), (12.1, -3.8), (13.4, -8.4), (11.0, -7.4)], [(11, -3.4), (12.2, -7.9)]))): fold(s, o, c, 1.25, .3, "second", under="main")
    fold(s, [(15.0, .6), (17.4, -2.2), (19.4, -7.6), (26.4, -15.6), (18.4, -12.0), (15.6, -6.6), (14.6, -2.4)], [(15.0, .6), (16.4, -4.0), (18.6, -9.4), (26.4, -15.6)], 1.0, .75, band=.3); fold(s, [(13.6, -11.0), (20.4, -12.2), (24.4, -15.0), (13.8, -14.2)], [(13.6, -12.4), (24.4, -15.0)], 1.0, .6, "second", under="main"); s.now = "body"
    return s

def pistol():
    import kit, shapely
    s = Sculpt(); kit.pistol(s, frame="dark", slide="dark", trim="accent"); kit.sights(s, "accent", base=8.8); kit.clip(s); kit.wrap(s, 4.3, 9.6, wires=6, slot="leather"); s.now = "action"; hole = G.box(1.7, 7.2, 6.3, 9.6)
    q = G.Polygon([(-7.0, 6.1), (-8.8, 9.9), (-3.6, 9.0), (6.5, 9.0), (8.8, 7.5), (6.4, 5.9)]).difference(hole); R = G.LineString([(-8.8, 9.9), (-4, 7.3), (1.8, 6.7), (8.8, 7.5)])
    for p in q.difference(R.buffer(.004)).geoms: s.plate(p, [(0, .9, "second"), (0, 1.26, "main"), (0, 1.34, "main"), (.14, 1.34, "second"), (.2, 1.34, "main")], field=lambda x, y: .42 * (1 - np.minimum(1, shapely.distance(shapely.points(np.column_stack([x, y])), R) / 2.0)), tight=.001)
    s.regions.append(("under", q))
    for o, c, z in (([(6.0, 8.6), (9.2, 9.3), (18.4, 9.0), (12.2, 7.5), (7.6, 7.3)], [(6.0, 8.6), (10, 8.4), (18.4, 9.0)], 1.05), ([(5.8, 7.0), (9.2, 8.1), (16.8, 6.9), (11.6, 6.1), (7.6, 5.7)], [(5.8, 7.0), (10, 7.1), (16.8, 6.9)], 1.28)): fold(s, o, c, z, .42, band=.16)
    crane(s, -3.5, 7.15, .42, 1.62, "second"); s.now = "body"
    fold(s, [(6.0, 5.1), (11, 5.7), (17.0, 3.6), (11.4, 3.3), (7.8, 2.6)], [(6.0, 5.1), (11, 4.5), (17.0, 3.6)], .95, .5, "second", under="main"); fold(s, [(-4, 5.4), (-10.0, 3.4), (-4.4, 3.4)], [(-4, 4.6), (-10, 3.4)], .12, .7, "second", under="main")
    stitch(s, [(-5.2, 5.5), (5.0, 5.5)], 1.27, step=.42, long=.26, r=.04); s.lathe([(.42, 1.1), (.42, 1.5), (.34, 1.58), (.28, 1.5, "glow"), (0, 1.66, "glow")], (4.6, 4.7, 0), n=18, slot="accent")
    s.now = "magazine"; s.plate([(-6.9, -5.0), (-5.0, -5.3), (-2, -5.7), (.2, -5.3), (-.5, -7.0), (-5.0, -7.8)], rnd(0, 1.48, .25, "dark", 4, more=[(.14, 0, "accent"), (.2, 0, "accent"), (.24, -.06, "dark")]), region="cap"); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s, ring="dark", trim="accent", slot="leather")
    # Three folded sheets, a wing whose last feather is the edge.
    fold(s, [(4.4, -1.4), (9, .8), (16, 2.2), (26.6, 8.6), (21.4, 1.4), (15.4, -2.2), (9.6, -3.0), (6.4, -4.8)], [(4.4, -1.4), (10, -1.0), (17, .6), (26.6, 8.6)], .1, .42, "metal", under="metal")
    fold(s, [(4.0, 1.0), (7.0, 3.4), (14.0, 4.3), (24.0, 8.0), (17.0, 2.4), (10.4, .2), (5.0, -1.0)], [(4.0, 1.0), (10, 2.0), (16, 3.4), (24, 8)], .36, .42, band=.22, name="sheet")
    fold(s, [(3.8, 2.2), (7.4, 5.0), (12.6, 5.4), (18.6, 8.8), (13.6, 4.0), (8.6, 2.2), (4.6, .8)], [(3.8, 2.2), (8.4, 3.6), (13, 4.7), (18.6, 8.8)], .62, .34, "second", under="main")
    s.plate([(3.0, 3.2), (4.4, 2.2), (5.2, .2), (4.6, -1.8), (3.0, -3.8), (3.5, -1.2), (3.5, 1.4)], rnd(0, 1.15, .24, "dark", 4, more=[(.12, 0, "accent"), (.2, 0, "accent"), (.24, -.05, "dark")]), region="guard"); stitch(s, [(6.2, -.2), (10.4, 1.0), (15.8, 2.8)], .74, step=.5, long=.3, r=.045)
    crane(s, 8.6, 1.1, .5, .84, "second"); fold(s, [(-9.0, .5), (-13.6, 2.6), (-10.9, -.1), (-13.0, -2.8), (-9.0, -.7)], [(-9.0, -.1), (-10.9, -.1)], .1, .3, "second", under="main"); return s

def lines(sculpt, k=1.0):
    """Waves and clouds, cut into the lacquer and printed in gold on the red sheets."""
    p = Pen(sculpt, 3); names = [n for n in p.regions if n in ("rib", "rib2", "cap", "clasp", "guard", "under")]
    for n in names:
        p.on(n, .26 * k); x0, y0, x1, y1 = p.q.bounds
        for row in range(int((y1 - y0) / (.42 * k)) + 2):
            for c in range(int((x1 - x0) / (.9 * k)) + 2):
                x, y = x0 + (c + row % 2 * .5) * .9 * k, y0 + row * .42 * k
                for r in (.45, .3, .15): p.line(circle(x, y, r * k, 16, 0, math.pi), .035)
        p.put(0)
    return p.done()
def art_rifle(): return lines(rifle())
def art_pistol(): return lines(pistol(), .8)
def art_knife(): return lines(knife(), .8)
