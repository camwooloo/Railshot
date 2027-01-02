"""First Print: a weapon out of a printed comic. Its lines are part of the shape, as it is drawn in ink: contours, hatching, rivets and torn plates in many layers."""
from kit import *
PAINTS = paints("#f4ecdb", "#ffb81c", "#9aa3c4", "#2a2536", "#ff4630", "#8ff6ff", "#2a2536", dict(main="paper", second="paper", metal="paper", dark="paper", accent="paper", leather="paper"))

def panel(s, o, z, slot="main", high=.35, bevel=.35, ink=.13, gap=.3, low=.9, holes=(), side=None, inner=True):
    """A plate with a slanted edge and a line of ink that runs along inside of it."""
    p = [(0, max(0, z - low), side or slot), (0, z, side or slot), (bevel, z + high, slot)]
    if inner: p += [(bevel + gap, z + high, slot), (bevel + gap, z + high + .02, "dark"), (bevel + gap + ink, z + high + .02, "dark"), (bevel + gap + ink, z + high, slot)]
    return s.plate(o, p, holes=holes, tight=.015)
def stroke(s, a, b, z, w=.12, slot="dark", bend=0.0):
    """One stroke of a pen: thick where it starts, and gone where it ends."""
    a, b = np.array(a, float), np.array(b, float); d = b - a; l = np.linalg.norm(d); n = np.array([-d[1], d[0]]) / l; m = (a + b) / 2 + n * bend
    P = [a - n * w * .35, a + n * w * .5 - d * .02, m + n * w * .5, b, m - n * w * .5]; V = np.array([[*p, z] for p in P]); s.add(V, np.array([(0, 2, 1), (0, 4, 2), (4, 3, 2)]), slot)
def hatch(s, x, y, way, n, size, z, step=.38, w=.13, slot="dark", fade=.6, turn=90, seed=1):
    """A row of strokes, each shorter than the last, as where a pen shades a plane."""
    g = np.random.default_rng(seed); a = math.radians(way); c = math.radians(way + turn)
    for i in range(n): l = size * (1 - fade * i / n) * g.uniform(.85, 1.1); p = (x + math.cos(a) * step * i, y + math.sin(a) * step * i); stroke(s, p, (p[0] + math.cos(c) * l, p[1] + math.sin(c) * l), z, w * (1 - .4 * i / n), slot)
def rivet(s, x, y, z, r=.32, slot="metal"): s.lathe([(r * 1.35, z - .05, "dark"), (r * 1.35, z + .02, "dark"), (r, z + .02, slot), (r, z + .1, slot), (r * .7, z + .2, slot), (0, z + .22, slot)], (x, y, 0), n=12, slot=slot); stroke(s, (x - r * .6, y - r * .3), (x + r * .6, y + r * .35), z + .245, .09)
def burst(s, x, y, r, n, z, slot="accent", deep=.55, seed=1, ring="dark", turn=0.0):
    """A star with uneven points, as behind a loud word."""
    g = np.random.default_rng(seed); p = []
    for i in range(n * 2): a = turn + math.tau * i / (n * 2); q = r * (g.uniform(.85, 1.2) if i % 2 == 0 else deep); p.append((x + q * math.cos(a), y + q * math.sin(a)))
    o = G.Polygon(p); s.plate(o.buffer(.16 * max(.5, r / 2.5), join_style="mitre"), [(0, z - .2, ring), (0, z, ring)], tight=.001); s.plate(o, [(0, z - .1, slot), (0, z + .1, slot), (r * .25, z + .22, slot)], tight=.001)
def bolt(s, p, z, slot="second"):
    o = G.Polygon(p); s.plate(o.buffer(.15, join_style="mitre", mitre_limit=3), [(0, z - .2, "dark"), (0, z, "dark")], tight=.001); s.plate(o, [(0, z, slot), (.0, z + .1, slot), (.12, z + .17, slot)], tight=.001)
def cat(s, x, y, r, z):
    """The mark of the press: a grinning cat with a cross for an eye."""
    o = [(x + a * r, y + b * r) for a, b in ((-.95, -.1), (-1.05, .55), (-.95, 1.35), (-.4, .85), (.4, .85), (.95, 1.35), (1.05, .55), (.95, -.1), (.55, -.62), (-.55, -.62))]
    s.plate(G.Polygon(o).buffer(.13 * r), [(0, z - .3, "dark"), (0, z + .02, "dark")]); s.plate(o, [(0, z, "main"), (0, z + .1, "main"), (.08 * r, z + .16, "main")]); t = z + .18
    for a in (.7, -.7): d = np.array([math.cos(a), math.sin(a)]) * .24 * r; m = np.array([x - .45 * r, y + .32 * r]); stroke(s, m - d, m + d, t, .16 * r); stroke(s, m + d, m - d, t, .16 * r)
    s.plate([(x + (.45 + .22 * math.cos(a)) * r, y + (.32 + .26 * math.sin(a)) * r) for a in np.linspace(0, math.tau, 14, endpoint=False)], [(0, z, "dark"), (0, t, "dark")]); s.plate([(x + (.5 + .07 * math.cos(a)) * r, y + (.4 + .07 * math.sin(a)) * r) for a in np.linspace(0, math.tau, 8, endpoint=False)], [(0, t, "main"), (0, t + .02, "main")])
    grin = [(x + a * r, y + b * r) for a, b in ((-.6, .0), (-.25, -.13), (.25, -.13), (.6, .0), (.42, -.38), (-.42, -.38))]; s.plate(grin, [(0, z, "accent"), (0, t, "accent")])
    for a in (-.35, -.12, .12, .35): stroke(s, (x + a * r, y - .05 * r), (x + a * .9 * r, y - .4 * r), t + .02, .07 * r)
    for a in (-1, 1): [stroke(s, (x + a * .62 * r, y + (.12 - k * .13) * r), (x + a * 1.35 * r, y + (.2 - k * .24) * r), t, .06 * r) for k in range(2)]
def jag(a, b, n, out, seed=1):
    """The points of a torn edge from a to b."""
    g = np.random.default_rng(seed); a, b = np.array(a, float), np.array(b, float); d = b - a; m = np.array([-d[1], d[0]]) / np.linalg.norm(d)
    return [tuple(a + d * ((i + (g.uniform(-.2, .2) if 0 < i < n else 0)) / n) + m * (out * g.uniform(.6, 1.1) if i % 2 else 0)) for i in range(n + 1)]
def spring(s, x0, x1, y, r, n, z=0, slot="metal"):
    a = np.linspace(0, math.tau * n, n * 9 + 1); s.tube([(x0 + (x1 - x0) * t / a[-1], y + r * math.cos(t), max(0, z + r * math.sin(t))) for t in a], .17, slot, 5)
def grip(s, top, long, back, deep, wide, n, tilt):
    """A handle of thick rolls of tape."""
    for i in range(n):
        t = i / (n - 1); y = top - long * t; c = -.9 - tilt * t; d = deep * (1 + .12 * math.sin(t * 5)); h = long / (n - 1) * 1.12
        s.plate([(c - d, y - h * .55 - .35, .25), (c + d, y - h * .55 + .15, .25), (c + d, y + h * .5 + .15, .25), (c - d, y + h * .5 - .35, .25)], [(0, 0, "dark"), (.0, wide - .35, "dark"), (.18, wide - .05 - .1 * (i % 2), "dark"), (.4, wide + .05 - .1 * (i % 2), "dark")], tight=.03)
        if i % 2: stroke(s, (c - d * .7, y - .2), (c + d * .5, y + .12), wide + .1, .12, "metal")

def rifle():
    import kit
    s = Sculpt(); kit.rifle(s, barrel="metal", frame="metal", trim="accent", coils=False, muzzle=False); kit.port(s, 1.55, "second", "metal", "accent", False); kit.scope(s, "dark", "second")
    s.parts_seen = True; Z = 1.55; hole = G.Polygon(line(PORT)).buffer(.45)
    # The receiver: a torn plate over a red one, over the dark insides.
    panel(s, [(-10.4, 4.2), (-11.6, 8.0), (-9.4, 11.0), (17.8, 11.2), (20.8, 9.4), (17.2, 7.6), (19.0, 5.0), (15.2, 5.6), (9.2, 3.9), (2, 4.6), (-3, 3.5)], 1.25, "accent", .2, .25, inner=False, holes=[hole])
    top = [(-9.8, 8.2), (-8.4, 10.9), (9.0, 10.9), (15.6, 11.0)] + jag((15.6, 11.0), (12.2, 5.9), 7, -.9, 3)[1:] + [(9.4, 6.4), (3.2, 5.2), (1.6, 6.0), (-1.2, 4.3), (-7.6, 4.9)]; panel(s, top, Z, "main", .38, .4, holes=[hole])
    panel(s, [(12.6, 10.6), (19.6, 9.9), (16.4, 8.9), (18.0, 7.5), (13.6, 7.9), (14.6, 9.1)], 1.9, "second", .25, .2, .09, .12)
    cat(s, -4.6, 7.2, 1.75, Z + .5); burst(s, -4.6, 7.4, 3.0, 12, Z + .32, "second", .72, 4)
    for x, y in ((-8.6, 9.7), (-7.4, 5.7), (8.4, 7.0), (11.9, 9.9)): rivet(s, x, y, Z + .36)
    hatch(s, -.9, 5.3, 20, 9, 1.5, Z + .4, .42); hatch(s, 1.0, 10.3, 0, 7, .9, Z + .4, .32, turn=-75); hatch(s, 11.2, 7.0, 55, 6, 1.5, Z + .4, .4, turn=70)
    # The front: a cage of plates that lie like the pages of a book, open in the middle.
    s.plate([(16, 3.4), (17.4, 10.2, .4), (31, 9.9, .4), (42, 9.0), (41, 6.9), (30, 4.6, .4)], rnd(0, .95, .3, "dark", 2)); spring(s, 19.5, 34, 7.9, 1.25, 9, .2)
    panel(s, [(15.2, 11.3)] + jag((34.0, 12.4), (15.2, 11.3), 1, 0)[:1] + [(32.6, 11.1), (43.6, 11.4), (41.4, 10.2), (52.4, 9.5), (41, 9.0), (31, 8.9), (26.4, 9.7), (18.6, 9.0), (16.6, 8.5)], 1.15, "main", .35, .35, .12, .22)
    panel(s, [(22.4, 11.0), (34.6, 11.2), (32.2, 10.2), (37.8, 9.8), (28.4, 9.6)], 1.55, "accent", .2, .18, inner=False)
    panel(s, [(15.0, 6.6), (20, 6.8), (27, 6.0), (33, 6.9), (50.4, 6.7), (39.6, 5.4), (41.4, 4.2), (33.0, 4.6), (34.0, 2.2), (27.8, 3.6), (26.4, 1.2), (21.6, 2.9), (17.8, .2), (15.8, 2.2)], 1.15, "second", .35, .35, .12, .22)
    panel(s, [(16.0, 5.6), (22.6, 5.7), (27.6, 5.0), (24.4, 4.4), (22.0, 3.9), (18.0, 2.2)], 1.5, "dark", .2, .2, inner=False)
    for i in range(5): x = 24.0 + i * 2.2; s.plate([(x, 11.0 - i * .05), (x + .9, 11.0 - i * .05), (x + .3, 10.0), (x - .6, 10.0)], [(0, 1.5, "dark"), (0, 1.82, "dark")])
    hatch(s, 36.2, 9.5, 0, 9, .95, 1.53, .45, turn=70); hatch(s, 30.0, 5.9, 0, 11, 1.5, 1.53, .46, turn=-105); hatch(s, 17.6, 10.5, 0, 9, 1.0, 1.53, .4, turn=-80)
    for x, y in ((16.9, 10.1), (22.8, 9.9), (17.1, 6.1), (30.6, 5.7)): rivet(s, x, y, 1.5, .28)
    # The muzzle: three blocks with fins, and a flash that never goes out.
    for i, (x, r) in enumerate(((44.6, 1.35), (47.6, 1.55), (50.6, 1.75), (53.6, 1.95))):
        s.lathe([(.9, x - .3, "dark"), (r, x, "metal" if i % 2 else "main"), (r, x + 1.5), (r - .3, x + 1.9, "dark"), (.9, x + 2.1, "dark")], (0, 7.9, 0), "x", 10, True, slot="metal" if i % 2 else "main")
        for k in (1, -1): s.plate([(x + .1, 7.9 + k * (r - .4)), (x + 1.5, 7.9 + k * (r - .4)), (x + .5, 7.9 + k * (r + 1.15)), (x - .9, 7.9 + k * (r + .7))], [(0, 0, "accent"), (0, .35, "accent"), (.15, .5, "accent")], tight=.001)
        hatch(s, x + .25, 7.2, 0, 3, .8, r + .05, .38, .1)
    s.lathe([(1.5, 55.6), (1.5, 56.0), (.85, 56.0, "dark"), (.7, 53, "dark"), (0, 53, "dark")], (0, 7.9, 0), "x", 10, True, slot="dark")
    # The stock: a zigzag of plates around a piston.
    s.plate([(-8, 9.8, .3), (-27, 9.9, .3), (-27, 8.2, .3), (-8, 7.9, .3)], rnd(0, .85, .25, "metal", 3)); spring(s, -10.5, -19.5, 8.9, 1.35, 6, .1, "accent")
    for x in (-10.4, -20.0): s.lathe([(1.0, x - .5), (1.75, x - .5), (1.9, x - .3), (1.9, x + .3), (1.75, x + .5), (1.0, x + .5)], (0, 8.9, 0), "x", 12, True, slot="dark")
    panel(s, [(-9.4, 6.2), (-14, 5.4), (-15.4, 6.6), (-21, 4.6), (-20.0, 3.2), (-24.8, .6), (-22.8, -.4), (-27.6, -4.8), (-29.6, -4.2), (-26.6, 1.8), (-28.4, 2.4), (-22.4, 7.0), (-9.8, 7.7)], .85, "second", .3, .3, .1, .2)
    panel(s, [(-20.6, 11.6), (-34.4, 13.4), (-31.0, 9.6), (-34.6, 8.4), (-31.2, 5.6), (-34.0, 1.8), (-30.8, 1.0), (-32.8, -5.6), (-27.4, .4), (-28.6, 1.6), (-24.8, 5.2), (-26.0, 6.2), (-21.8, 8.8)], 1.15, "main", .4, .4, .14, .28)
    bolt(s, [(-30.0, 10.9), (-24.0, 10.6), (-25.6, 8.9), (-23.9, 8.7), (-28.6, 4.3), (-27.3, 7.2), (-29.4, 7.3)], 1.62, "accent"); hatch(s, -31.6, -.5, 62, 7, 1.3, 1.57, .5, turn=-95); hatch(s, -22.9, 10.9, 180, 5, .9, 1.57, .4, turn=95); hatch(s, -12.4, 7.3, 180, 10, .95, 1.17, .42, turn=100)
    for x, y in ((-30.0, 2.4), (-10.6, 6.9), (-27.5, -3.0)): rivet(s, x, y, 1.2 if x > -30 else 1.56, .28)
    grip(s, 3.9, 9.4, 0, 2.05, 1.35, 8, 2.9); panel(s, [(-7.2, -5.2), (-5.4, -6.2), (-1.6, -5.6), (-.4, -6.4), (-1.6, -8.0), (-6.4, -8.6)], 1.25, "accent", .25, .25, .08, .12)
    # The magazine: a dark case with yellow plates, and its shells drawn on it.
    s.now = "magazine"; s.plate([(9.9, 4.2), (15.4, 4.2), (15.7, -2, "s"), (18.2, -8, "s"), (22.6, -13.6), (15.0, -12.3), (11.6, -6.4, "s"), (10.2, -1, "s")], rnd(0, 1.0, .3, "dark", 2))
    panel(s, [(10.6, 1.0), (15.2, 1.0), (15.5, -2.4), (17.3, -6.8), (16.0, -7.6), (17.6, -9.2), (21.0, -13.0), (15.6, -12.0), (12.3, -6.6), (13.2, -5.8), (11.0, -2.0)], 1.0, "second", .3, .3, .1, .15)
    for i in range(4): t = i / 3; x, y = 12.9 + 3.2 * t ** 1.5, -.6 - 8.0 * t; s.plate([(x - 1.0, y + .5), (x + .5, y + .2), (x + 1.3, y - .25), (x + .4, y - .6), (x - 1.0, y - .3)], [(0, 1.2, "dark"), (0, 1.36, "dark"), (.12, 1.36, "main"), (.12, 1.44, "main")], tight=.001)
    panel(s, [(14.0, -11.6), (19.6, -12.5), (24.6, -14.8), (14.2, -14.2)], 1.2, "accent", .25, .25, inner=False); s.now = "body"; return s

def pistol():
    import kit
    s = Sculpt(); kit.pistol(s, barrel="metal", frame="dark", slide="metal", trim="accent"); kit.sights(s, "accent", base=8.8); s.now = "action"
    panel(s, [(-7.2, 6.0), (-8.8, 9.0), (1.8, 9.0), (1.5, 7.2), (6.0, 7.0), (6.2, 9.0), (11.6, 9.1), (10.6, 8.4), (16.8, 7.8), (13.2, 6.0)], 1.12, "main", .22, .2, .08, .14, low=1.2)
    panel(s, [(6.4, 7.7), (9.6, 7.8), (8.9, 7.3), (13.4, 7.2), (8.4, 6.5), (8.9, 7.0)], 1.36, "accent", .12, .1, inner=False); cat(s, -4.5, 7.35, .8, 1.36); burst(s, -4.5, 7.45, 1.35, 11, 1.24, "second", .72, 5)
    hatch(s, -2.3, 6.5, 0, 9, .8, 1.36, .24, .08); hatch(s, 7.0, 8.6, 0, 8, .5, 1.36, .24, .07, turn=-80); hatch(s, -7.3, 8.5, 0, 4, .7, 1.36, .26, .08, turn=-90); rivet(s, 12.2, 6.75, 1.33, .17); rivet(s, .6, 8.3, 1.33, .17)
    s.now = "body"; panel(s, [(-6.0, 5.5), (4.6, 5.6), (13.8, 5.6), (11.2, 4.7), (12.2, 3.9), (7.8, 4.2), (6.6, 3.6), (3, 4.4), (-3.6, 4.1), (-8.0, 3.6)], 1.15, "second", .2, .18, .07, .12); hatch(s, 8.2, 4.5, 0, 9, .65, 1.38, .25, .07); rivet(s, -4.2, 4.9, 1.34, .17); rivet(s, 6.6, 4.9, 1.34, .17)
    for k in range(3): s.plate([(12.6 + k * .9, 8.9 - k * .12), (13.2 + k * .9, 8.8 - k * .12), (12.9 + k * .9, 9.9 - k * .2)], [(0, 0, "accent"), (0, .4, "accent")], tight=.001)
    grip(s, 3.6, 8.6, 0, 1.95, 1.3, 9, 2.5); s.now = "magazine"; s.plate([(-4.6, -4.4), (-.6, -4.2), (-.8, -6.2), (-5, -6.2)], rnd(0, 1.0, .2, "dark", 2)); panel(s, [(-7.2, -5.0), (-5.2, -5.5), (-1.8, -5.2), (.4, -5.7), (-.8, -7.1), (-5.4, -7.8)], 1.22, "accent", .22, .2, .07, .1); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s, slot="dark", ring="accent", trim="second", wires=10)
    s.plate([(3.6, 1.6), (8, 2.7), (8.8, 2.1), (13, 3.5), (13.8, 2.9), (25.6, 6.8), (21, 1.2), (19.4, 1.0), (16.6, -1.9), (15.2, -1.5), (10.6, -3.2), (9.8, -2.4), (6.0, -4.0), (3.6, -1.4)], [(0, 0, "main"), (0, .05, "main"), (.75, .36, "main"), (.75, .4, "dark"), (.9, .4, "dark"), (.9, .36, "metal"), (1.5, .46, "metal")], tight=.001)
    panel(s, [(5.4, 1.4), (10.2, 2.3), (9.6, 1.6), (18.8, 3.8), (13.6, .2), (11.0, -.2), (11.6, .6), (5.6, -.5)], .5, "accent", .14, .14, inner=False, low=.3); hatch(s, 6.2, -.9, 8, 12, 1.1, .5, .42, .1, turn=-100); hatch(s, 14.6, 3.1, 18, 9, .5, .42, .5, .08, turn=-110)
    for i in range(3): s.plate([(8.0 + i * 1.5, .25 + i * .32), (8.7 + i * 1.5, .4 + i * .32), (8.4 + i * 1.5, 1.35 + i * .36), (7.7 + i * 1.5, 1.2 + i * .32)], [(0, .5, "main"), (0, .72, "main")])
    panel(s, [(2.4, 3.8), (3.6, 1.4), (3.5, -1.3), (2.0, -4.8), (5.0, -2.6), (5.6, -.2), (5.2, 2.0)], .85, "second", .25, .22, .08, .12); cat(s, 4.45, -.2, .62, 1.12); return s
