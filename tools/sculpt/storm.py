"""Storm Coil: smooth white shells around copper windings, with a storm caught between them."""
from kit import *
from serpent import loft, face
PAINTS = paints("#e4e8ea", "#1d2836", "#8c9aa6", "#10151c", "#c9783c", "#5cf2ff", "#20262e", dict(main="ceramic", second="ceramic", accent="gold", leather="wrap"))

def shell(s, o, z, high=.9, wide=1.5, holes=(), name=None, slot="main", lip="accent", low=.9):
    """A shell as smooth as a pebble: a copper lip at its foot, a groove, and then a soft swell."""
    s.plate(o, [(0, max(0, z - low), lip), (0, z - .05, lip), (.05, z, lip), (.13, z, lip), (.16, z - .2, "dark"), (.26, z - .2, "dark")], holes=holes, tight=.012)
    g = G.Polygon(line(o)).difference(ops.unary_union([h if isinstance(h, G.base.BaseGeometry) else G.Polygon(line(h)) for h in holes])) if len(holes) else G.Polygon(line(o)); dome(s, g.buffer(-.19), z, high, wide, slot, name=name, step=min(.75, wide * .55), foot=.04)
def winding(s, x0, x1, y, r, wire=.24, slot="accent", bars=True, tilt=.0):
    """Wire wound around a core along x, half of it."""
    n = int((x1 - x0) / (wire * 1.9)); s.lathe([(r - wire * .3, x0), (r - wire * .3, x1)], (0, y, 0), "x", 22, True, slot="dark")
    for i in range(n): x = x0 + (i + .5) * (x1 - x0) / n; a = np.linspace(0, math.pi, 10); s.tube([(x + tilt * math.cos(t), y + (r + wire * .5) * math.cos(t), (r + wire * .5) * math.sin(t)) for t in a], wire, slot, 5)
def torus(s, at, R, r, turns=22, slot="accent", core="dark", wire=.17):
    """A ring with wire wound around it, as in a coil of a storm."""
    s.ring(at, R, r, core, None, 48, 10)
    for i in range(turns):
        a = math.tau * i / turns; d = np.array([math.cos(a), math.sin(a), 0]); e = np.array([-d[1], d[0], 0]) * .5; q = []
        for t in np.linspace(-.35, math.pi + .35, 7): q.append(tuple(np.array(at) + d * (R + (r + wire * .4) * math.cos(t)) + e * (t / math.pi - .5) * r + [0, 0, (r + wire * .4) * math.sin(t)]))
        s.tube(q, wire, slot, 5)
def bolt(s, a, b, z, seed, wide=.07, rough=.32, forks=2, slot="glow"):
    """Lightning from one place to another."""
    g = np.random.default_rng(seed); a, b = np.array(a, float), np.array(b, float); d = b - a; l = np.linalg.norm(d); n = np.array([-d[1], d[0]]) / l; k = max(3, int(l / .8)); p = [a + d * t + n * (g.normal(0, rough) if 0 < t < 1 else 0) for t in np.linspace(0, 1, k + 1)]
    s.tube([(*q, z + .1 * math.sin(i * 2.1)) for i, q in enumerate(p)], wide, slot, 5)
    for _ in range(forks): i = g.integers(1, k); q = p[i]; e = (d / l * g.uniform(.5, .9) + n * g.choice((-1, 1)) * g.uniform(.5, .9)) * l * .16; s.tube([(*q, z), (*(q + e * .5 + n * .1), z + .05), (*(q + e), z)], wide * .7, slot, 4)
def cable(s, pts, r=.26, slot="dark", clips=3):
    xy = line([(x, y, "s") for x, y, _ in pts], closed=False, fine=.24); z = np.interp(np.linspace(0, 1, len(xy)), np.linspace(0, 1, len(pts)), [p[2] for p in pts]); p = np.column_stack([xy, z]); s.tube(p, r, slot, 10)
    for i in range(clips): j = int((i + .5) / clips * (len(p) - 1)); s.tube(p[max(0, j - 2):j + 3], r * 1.25, "accent", 12)
def insulator(s, x0, n, y, r, step=.75, slot="main", core="dark"):
    """Ribbed porcelain, as on a power line."""
    prof = [(r * .6, x0)]
    for i in range(n): x = x0 + i * step; prof += [(r * .62, x + .05), (r * .98, x + .16), (r, x + .26), (r * .92, x + .36), (r * .62, x + .5)]
    s.lathe([(a, b, slot) for a, b in prof], (0, y, 0), "x", 22, True, slot=slot)

def rifle():
    import kit
    s = Sculpt(); kit.rifle(s, coils=False, muzzle=False); kit.port(s, 1.75, "accent", "metal", "accent"); kit.scope(s, "second", "accent"); kit.wrap(s); kit.case(s, "second", "accent", "metal")
    hole = G.Polygon(line(PORT)).buffer(.45); eye = circle(-4.6, 7.7, 2.15, 60)
    shell(s, [(-12.2, 8.2, 1.2), (-9, 11.4, "s"), (-1, 11.0, "s"), (9, 11.35, "s"), (17.4, 10.9, 1.4), (19.4, 7.9, "s"), (17.6, 5.4, 1.0), (10.6, 6.3, "s"), (4.6, 4.9, "s"), (-3, 3.9, "s"), (-9.6, 4.6, 1.6)], 1.45, 1.0, 1.9, [hole, eye], "leaf")
    # A ring coil behind a round window, with the storm in the middle.
    s.plate(circle(-4.6, 7.7, 2.5, 60), rnd(1.0, 1.35, .1, "dark", 2)); torus(s, (-4.6, 7.7, 1.55), 1.5, .36, 20, wire=.2); s.ring((-4.6, 7.7, 2.05), 2.2, .17, "accent", None, 48, 6); s.ball((-4.6, 7.7, 1.55), .62, "glow", 18)
    for i in range(3): a = .5 + i * math.tau / 3; bolt(s, (-4.6, 7.7), (-4.6 + 1.25 * math.cos(a), 7.7 + 1.25 * math.sin(a)), 2.0, i, .05, .15, 0)
    # The great coil around the barrel, seen between shells that run to fine points.
    winding(s, 19.5, 33.5, 7.9, 2.05, .37)
    for x in (19.2, 26.6, 33.8): s.lathe([(1.2, x - .6), (2.5, x - .6), (2.72, x - .45), (2.72, x + .45), (2.5, x + .6), (1.2, x + .6)], (0, 7.9, 0), "x", 26, True, slot="second"); s.lathe([(2.74, x - .15), (2.8, x - .1), (2.8, x + .1), (2.74, x + .15)], (0, 7.9, 0), "x", 26, True, slot="glow")
    shell(s, [(16.6, 11.1, .6), (26, 12.0, "s"), (37, 11.2, "s"), (50.5, 9.8), (38, 9.55, "s"), (27, 9.75, "s"), (18.4, 9.0, .6)], 1.1, .95, 1.1, name="upper"); shell(s, [(16.2, 2.8, .8), (24, 2.0, "s"), (34, 3.5, "s"), (51.5, 6.3), (37, 6.2, "s"), (27, 6.0, "s"), (18.6, 6.5, .6)], 1.1, .95, 1.1, name="lower")
    shell(s, [(21, 1.9), (26.5, 1.2, "s"), (34.5, 1.3), (29, 2.7, "s")], .7, .5, .5, slot="second", name="fin")
    insulator(s, 35.0, 8, 7.9, 1.55); s.lathe([(1.0, 41.2), (1.5, 41.3), (1.5, 42.3), (1.0, 42.4)], (0, 7.9, 0), "x", 22, True, slot="accent")
    # Two prongs around the muzzle, and a ball of light between them.
    for a, b in ((1, 1), (-1, .85)):
        s.plate([(43.2, 7.9 + a * .8), (43.6, 7.9 + a * 2.0 * b, .5), (48, 7.9 + a * 2.9 * b, "s"), (53, 7.9 + a * 2.7 * b, "s"), (58.6, 7.9 + a * 1.2 * b), (53.4, 7.9 + a * 1.7 * b, "s"), (49, 7.9 + a * 1.75 * b, "s"), (46, 7.9 + a * .9, .4)], rnd(0, .8, .3, "second", 4)); s.tube([(45, 7.9 + a * 2.55 * b, .55), (48.5, 7.9 + a * 2.5 * b, .8), (53, 7.9 + a * 2.25 * b, .8), (57, 7.9 + a * 1.5 * b, .4)], .15, "accent", 6)
        for x in (47.2, 48.5, 49.8, 51.1): s.tube([(x, 7.9 + a * 1.75 * b, .62), (x, 7.9 + a * 2.3 * b, .98), (x, 7.9 + a * 2.85 * b, .6)], .16, "accent", 6)
    s.lathe([(.9, 42.4), (1.45, 42.6), (1.45, 44.6), (1.1, 44.9, "dark"), (.6, 45, "dark"), (0, 44.8, "dark")], (0, 7.9, 0), "x", 22, True, slot="metal"); s.ball((52.4, 7.9, 0), .72, "glow", 18)
    for i, (a, b) in enumerate((((45, 8.1), (51.8, 8.1)), ((52.6, 8.3), (57.4, 9.1)), ((52.6, 7.5), (57.2, 6.8)))): bolt(s, a, b, .2, 20 + i, .065, .25, 1)
    for i, (a, b) in enumerate((((20.2, 9.2), (26, 7.2)), ((27.2, 6.9), (33.3, 8.8)))): bolt(s, a, b, 2.9, 40 + i, .06, .35, 2)
    cable(s, [(17.0, 4.6, 1.6), (21, 4.9, 2.6), (26, 6.1, 2.9), (31, 5.0, 2.5), (35, 6.4, 1.6)], .24); cable(s, [(-8.8, 5.4, 1.9), (-12.8, 3.6, 1.5), (-16.5, 4.8, 1.3), (-19.0, 6.2, 1.2)], .3)
    # The stock: a smooth hook of shell with a second coil in it.
    s.plate([(-9, 9.9, .4), (-17, 9.2, "s"), (-25, 9.9, "s"), (-24, 4.4, "s"), (-17, 6.2, "s"), (-9, 5.6, .5)], rnd(0, 1.0, .35, "second", 4)); ring = circle(-23.0, 5.6, 3.0, 60)
    shell(s, [(-14.0, 10.3, "s"), (-22, 11.0, "s"), (-29.4, 10.8, 1.2), (-31.2, 4.0, "s"), (-29.9, -4.6), (-25.6, -1.6, "s"), (-20.2, 1.5, "s"), (-16.6, 5.6, "s")], .75, 1.0, 1.7, [ring], "stock")
    s.plate(circle(-23.0, 5.6, 3.3, 60), rnd(0, .55, .1, "dark", 2)); torus(s, (-23, 5.6, .8), 2.15, .5, 20, wire=.26); s.ring((-23, 5.6, 1.3), 3.05, .18, "accent", None, 48, 6); s.ball((-23, 5.6, .8), .85, "glow", 20)
    for i in range(4): a = .3 + i * math.tau / 4; bolt(s, (-23, 5.6), (-23 + 1.8 * math.cos(a), 5.6 + 1.8 * math.sin(a)), 1.35, 60 + i, .06, .2, 1)
    s.plate([(-29.6, 9.9, .4), (-31.2, 10.2, .5), (-33.0, 3.6, "s"), (-31.4, -5.6), (-30.2, -4.0), (-31.2, 3.6, "s")], rnd(0, 1.25, .4, "second", 4, more=[(.45, 0, "second")]))
    shell(s, [(-7.0, -4.5), (-2, -5.3), (0, -4.9), (-1.2, -7.0, .8), (-5.4, -7.7, .8)], 1.0, .5, .7, name="cap"); s.now = "magazine"; shell(s, [(15.6, 1.4, .5), (16.6, -3, "s"), (19.2, -8, "s"), (24.8, -14.0), (18.4, -11.6, "s"), (15.6, -6.0, "s"), (14.2, -1.0, "s"), (14.2, 1.0, .3)], .95, .55, .8, name="wing"); s.now = "body"; return s

def pistol():
    import kit
    s = Sculpt(); kit.pistol(s, frame="second", slide="dark"); kit.sights(s, base=8.8); kit.clip(s, "second"); kit.wrap(s, 4.3, 9.6, wires=6); s.now = "action"
    eye = circle(-4.0, 7.5, 1.05, 40); shell(s, [(-6.6, 6.0, .4), (-8.6, 7.6, "s"), (-7.6, 9.2, .5), (-3, 9.05, "s"), (1.7, 8.9, .3), (1.5, 7.2, .3), (5.4, 6.9, .4), (5.0, 6.0, .3)], 1.34, .4, .8, [eye], "leaf")
    s.plate(circle(-4, 7.5, 1.2, 40), rnd(.8, 1.25, .08, "dark", 2)); torus(s, (-4, 7.5, 1.4), .68, .19, 18, wire=.09); s.ring((-4, 7.5, 1.7), 1.08, .09, "accent", None, 48, 7); s.ball((-4, 7.5, 1.4), .3, "glow", 14)
    winding(s, 6.3, 11.6, 7.4, 1.22, .17); shell(s, [(5.9, 9.1, .3), (10, 9.35, "s"), (17.6, 8.5), (12, 8.35, "s"), (6.2, 8.3, .2)], .75, .45, .4, name="upper"); shell(s, [(5.6, 6.0, .2), (10, 5.9, "s"), (17.2, 6.5), (11, 6.75, "s"), (6.4, 6.7, .2)], .75, .45, .35, name="lower")
    s.lathe([(1.0, 11.6), (1.4, 11.7), (1.4, 12.3), (1.0, 12.4)], (0, 7.4, 0), "x", 26, True, slot="second"); s.lathe([(1.42, 11.9), (1.45, 11.95), (1.45, 12.05), (1.42, 12.1)], (0, 7.4, 0), "x", 26, True, slot="glow"); bolt(s, (6.6, 7.9), (11.4, 7.0), 1.6, 3, .04, .2, 2)
    s.now = "body"; shell(s, [(-5.6, 5.5, .3), (2, 5.55, "s"), (8, 5.3, "s"), (14.8, 4.5), (8, 3.6, "s"), (3, 4.2, "s"), (-4.0, 4.0, .5)], 1.42, .35, .6, name="under"); cable(s, [(-3.6, 4.4, 1.4), (-7.2, 4.2, 1.0), (-7.6, 5.6, .9), (-6.0, 5.7, 1.0)], .15, clips=2)
    s.now = "magazine"; shell(s, [(-6.9, -5.0), (-2, -5.7), (.2, -5.3), (-.6, -7.0, .5), (-4.9, -7.8, .5)], 1.15, .35, .5, name="cap"); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s, ring="second")
    s.plate([(4.0, 1.5), (9, 2.6, "s"), (16, 4.3, "s"), (25.4, 8.0), (21, 2.4, "s"), (15, -1.6, "s"), (8.6, -2.3, "s"), (4.0, -1.5)], blade(0, .05, .42, 1.7, "accent", "metal"), region="blade", tight=.001)
    shell(s, [(3.8, 2.2, .4), (8, 3.3, "s"), (13.4, 4.3, "s"), (19.8, 6.6), (14, 2.3, "s"), (10, .9, "s"), (7.0, -.2, "s"), (4.0, -.6, .4)], .45, .5, .8, name="spine", low=.5)
    winding(s, 4.8, 9.4, -1.25, .62, .12); s.ball((9.9, -1.25, 0), .5, "glow", 14); s.lathe([(.3, 4.2), (.85, 4.3), (.85, 4.8), (.3, 4.9)], (0, -1.25, 0), "x", 22, True, slot="second")
    bolt(s, (10.2, -1.0), (16.5, 1.2), .5, 4, .06, .22, 2); bolt(s, (16.5, 1.2), (23.0, 5.2), .42, 5, .05, .22, 2); torus(s, (7.0, 1.7, .9), .62, .17, 16, wire=.08); s.ball((7.0, 1.7, .95), .28, "glow", 12)
    shell(s, [(2.6, 3.2), (4.6, 2.4, "s"), (5.2, 0, "s"), (4.6, -2.3, "s"), (2.6, -3.6), (3.6, -1, "s"), (3.6, 1.2, "s")], .85, .35, .45, slot="second", name="guard")
    torus(s, (-7.4, -.1, .1), 1.9, .42, 20, wire=.12); return s

def traces(sculpt, k=1.0):
    """Thin copper lines along the shells, and lines of light in the dark ones."""
    p = Pen(sculpt, 9)
    for n in [n for n in p.regions if n in ("leaf", "stock", "upper", "lower", "cap", "wing", "under", "spine")]:
        p.on(n, .5 * k); p.edge(.42 * k, .05 * k); p.put(1); p.on(n, .5 * k); p.edge(.56 * k, .035 * k); p.put(0)
    if "leaf" not in p.regions: return p.done()
    p.on("leaf", .9 * k); x0, y0, x1, y1 = p.q.bounds
    for i in range(7):
        y = y0 + (i + .8) / 8 * (y1 - y0); x = x0 + p.r.uniform(.25, .5) * (x1 - x0); q = [(x, y)]
        for _ in range(5): l = p.r.uniform(1, 2.6) * k; q.append((q[-1][0] + l, q[-1][1])); d = p.r.choice((-.5, .5)) * k; q.append((q[-1][0] + .5 * k, q[-1][1] + d))
        p.line(q, .05 * k); p.dot(*q[0], .13 * k); p.dot(*q[-1], .13 * k)
    p.put(1); return p.done()
def art_rifle(): return traces(rifle())
def art_pistol(): return traces(pistol(), .6)
def art_knife(): return traces(knife(), .6)
