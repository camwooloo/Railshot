"""Ember Vein: a weapon that grew in a volcano. Black glass breaks open over a crust that glows from inside."""
from kit import *
PAINTS = paints("#2a2422", "#3a1710", "#3b3230", "#171313", "#332a26", "#ff7a1e", "#2a1b16", dict(main="stone", accent="stone", second="char", leather="wrap"))

def split(points, cuts, gap=.28, seed=1, jag=.35):
    """Breaks an outline along lines: the pieces stand a little apart, with edges as of broken glass."""
    r = np.random.default_rng(seed); q = G.Polygon(line(points)).buffer(0); parts = [q]
    for a, b in cuts:
        a, b = np.array(a, float), np.array(b, float); n = np.array([a[1] - b[1], b[0] - a[0]]); n /= np.linalg.norm(n)
        t = np.linspace(0, 1, 7); w = [a + (b - a) * k + n * (r.uniform(-jag, jag) if 0 < k < 1 else 0) for k in t]; cut = G.LineString(w).buffer(gap / 2, join_style="mitre", cap_style="flat")
        parts = [g for p in parts for g in (lambda d: d.geoms if hasattr(d, "geoms") else [d])(p.difference(cut)) if g.area > .25]
    return parts
def glass(s, parts, z, high=.5, wide=.8, seed=1, slot="main", lift=.22, tilt=.07):
    """Every piece at its own height and lean, over the glow. Its edge shows how thick it is."""
    r = np.random.default_rng(seed)
    for p in parts:
        c = p.centroid; a, b = r.uniform(-tilt, tilt, 2); d = r.uniform(0, lift); f = lambda x, y, a=a, b=b, c=c: (x - c.x) * a + (y - c.y) * b
        s.plate(p, [(0, z + d - .8, slot), (0, z + d, slot), (.07, z + d + .09, slot), (wide * .55, z + d + high * .55, slot), (wide, z + d + high * .8, slot), (wide * 1.6, z + d + high, slot)], field=f, tight=.01)
def spikes(s, list, slot="main"):
    """Crystals: a foot, a tip, how wide and how thick."""
    for (x0, y0), (x1, y1), w, z in list:
        d = np.array([x1 - x0, y1 - y0]); l = np.linalg.norm(d); d /= l; n = np.array([-d[1], d[0]]); a = np.array([x0, y0]); P = lambda t, k: tuple(a + d * l * t + n * w * k)
        s.plate([P(0, -.6), P(.25, -1), P(.8, -.5), P(1, 0), P(.72, .62), P(.2, 1), P(0, .7)], facet(0, .05 * z, w * .75, z, slot), tight=.001)

def rifle(s=None):
    s = Sculpt(); rifle_in(s); return s
def rifle_in(s):
    import kit
    kit.rifle(s, frame="dark", trim="metal"); kit.port(s, 1.35, "metal"); kit.scope(s, "dark", "metal"); kit.wrap(s, wire="metal", slot="leather"); kit.case(s, "dark", "metal", None)
    # The crust below, which shows between the glass.
    crust = [(-10.4, 6.4), (-9.8, 10.6, .6), (4, 10.9, .5), (17, 10.6, .5), (22, 9.0, .5), (20, 5.6, .6), (10, 6.6, .5), (2, 5.2, .5), (-5, 4.9, .6)]
    s.plate(crust, rnd(.9, 1.72, .35, "second", 3), holes=[PORT], region="crust")
    over = [(-12.2, 8.6), (-10.2, 11.7), (-5.5, 11.3), (3.4, 11.7), (11, 11.2), (17, 11.9), (24.6, 9.8), (20.6, 5.2), (13.6, 6.5), (8.6, 5.9), (3.6, 4.5), (-4.0, 4.2), (-9.4, 5.9)]
    glass(s, [q.difference(G.Polygon(line(PORT)).buffer(.45)) for q in split(over, [((-7, 3), (-4.6, 13)), ((-1.6, 13), (1.0, 3)), ((-13, 7.4), (2, 8.2)), ((11.6, 13), (13, 4)), ((1.2, 7.1), (13, 7.5)), ((13, 8.9), (25, 7.4))], .42, 3)], 1.72, .55, .8, 5)
    # The fore-end: long crystals that lean ahead and lie over each other.
    s.plate([(16, 4.6), (18, 10.4, .6), (30, 10.0, .6), (42, 8.9), (40, 6.9), (30, 5.0, .6)], rnd(0, 1.4, .4, "second", 3), region="crust2")
    for o, z, h in (([(17.6, 9.2), (21.6, 11.9), (30, 11.3), (44.8, 9.9), (36, 8.9), (27, 8.5)], 1.15, .7), ([(18.4, 6.9), (23.5, 8.5), (33, 8.3), (47.6, 7.2), (37.2, 6.3), (26.4, 5.7)], 1.4, .75), ([(17.0, 4.9), (22, 5.5), (29, 5.2), (40.6, 4.0), (31, 3.4), (22.6, 2.6), (18.6, .2)], 1.2, .8)):
        cut = split(o, [((o[0][0] + 10.5, 0), (o[0][0] + 13.5, 14))], .3, int(o[0][0] * 10)); glass(s, cut, z, h, 1.0, int(z * 10), tilt=.02, lift=.12)
    spikes(s, [((25, 10.8), (34, 14.0), .75, .8), ((29.5, 10.6), (36.4, 12.6), .5, .55), ((21.5, 11.4), (26.2, 13.3), .6, .7), ((23, 3.4), (31.5, .2), .75, .8), ((27, 3.9), (33.6, 2.0), .5, .6)])
    # Claws of glass around the muzzle.
    for y, z, a in ((9.55, .15, 0), (8.5, 1.45, 1), (6.9, 1.2, 2)):
        d = np.array([0, y - 7.9, z]); d /= np.linalg.norm(d); s.tube([np.array([x, 7.9, 0]) + d * r for x, r in ((46.4, 1.1), (48, 1.9), (51.5, 2.35), (55.5, 2.0), (59.4, 1.0))], [.3, .55, .55, .36, 0], "main", 5)
    for x in (48.9, 51.5): s.lathe([(1.14, x - .2), (1.24, x), (1.24, x + .3), (1.14, x + .5)], (0, 7.9, 0), "x", 24, True, slot="glow")
    # The stock: three blades of glass around a burning heart.
    s.plate([(-9, 9.6, .4), (-18, 9.9, .5), (-28.4, 8.0, .5), (-28.8, 1.6, .6), (-25.6, .6, .5), (-23.4, 4.6, .8), (-16, 6.0, .8), (-9, 5.4, .4)], rnd(0, 1.25, .4, "second", 4), holes=[[(-13.4, 8.6, .4), (-21.4, 8.5, .4), (-22.6, 7.0, .4), (-14.2, 6.9, .5)]], region="crust3")
    s.plate([(-13.8, 8.3, .3), (-21.2, 8.2, .3), (-22.0, 7.2, .3), (-14.4, 7.2, .3)], [(0, .2, "glow"), (.3, .5, "glow"), (.5, .6, "glow")])
    for i in range(5): s.plate([(-14.8 - i * 1.5, 8.6), (-15.3 - i * 1.5, 8.6), (-15.7 - i * 1.5, 6.9), (-15.2 - i * 1.5, 6.9)], rnd(0, .95, .12, "metal", 2))
    glass(s, split([(-10, 11.2), (-17, 10.6), (-25, 11.4), (-34.6, 13.6), (-30.6, 9.2), (-27, 8.3), (-22, 9.3), (-11.6, 9.2)], [((-20, 14), (-18.4, 7))], .35, 4), 1.1, .6, .9, 2, tilt=.03)
    glass(s, split([(-30.2, 9.0), (-26.4, 7.6), (-24.6, 3.0), (-22.6, .8), (-27.6, -6.4), (-29.4, -1), (-33.2, 3.4), (-30.4, 5)], [((-34, 1.2), (-22, 3.4))], .35, 8), 1.1, .65, .9, 3, tilt=.03)
    glass(s, split([(-9.4, 6.8), (-15, 6.5), (-22.6, 5.6), (-19, 3.6), (-12.6, 3.6), (-8.4, 4.4)], [((-15.6, 8), (-14.4, 2))], .3, 9), .95, .5, .8, 6, tilt=.03)
    spikes(s, [((-27, 10.4), (-31.5, 16.2), .7, .7), ((-23.4, 10.6), (-25.4, 14.4), .5, .55)])
    # Crystals around the sight and below the handle. They stay below the line of sight.
    spikes(s, [((-1.6, 12.1), (-4.4, 13.0), .55, .6), ((2.8, 12.0), (4.6, 12.8), .45, .5)])
    s.plate([(-7.6, -4.4), (-5.6, -5.0), (-2, -5.2), (-.2, -4.8), (-1.4, -7.4), (-5.2, -8.6)], facet(0, 1.1, .8, .5), region="cap")
    spikes(s, [((-5.4, 4.6), (-10.6, 2.4), .8, .8)])
    s.now = "magazine"; glass(s, split([(14.9, .2), (16.6, -2.4), (19.4, -7.6), (25.4, -15.4), (18.2, -14.2), (13.6, -12.2), (16.4, -9.4), (15.4, -5)], [((13, -7.6), (20, -4.6)), ((13, -12.4), (22, -9.2))], .35, 6), .95, .55, .8, 7, tilt=.03)
    glass(s, split([(9.5, 1.0), (11.6, .6), (12.0, -4.4), (13.8, -10.2), (11.6, -8.0), (9.8, -3)], [((8, -3), (14, -2.2))], .25, 2), .95, .42, .6, 8, tilt=.03); s.now = "body"

def pistol():
    import kit
    s = Sculpt(); kit.pistol(s, frame="dark", slide="second", trim="metal"); kit.sights(s, "metal", base=8.8); kit.clip(s); kit.wrap(s, 4.3, 9.6, wires=6, wire="metal"); s.now = "action"
    s.plate([(-5.8, 6.05), (-5.8, 8.6, .4), (1.9, 8.7, .2), (2.1, 7.4), (5.8, 7.4), (6.1, 8.7, .2), (12.6, 8.5, .4), (13.0, 6.05)], rnd(.5, 1.2, .2, "second", 3), region="crust")
    hole = G.box(1.7, 7.2, 6.3, 9.6)
    for o, c, k in (([(-9.8, 10.2), (-4.6, 9.2), (2.0, 9.2), (1.4, 6.9), (2.4, 5.7), (-4.4, 5.9), (-7.2, 6.4)], [((-3.4, 10), (-1.6, 5)), ((-9, 7.6), (-1.6, 7.8))], 2), ([(6.0, 9.2), (11.4, 9.4), (18.6, 7.9), (14.4, 7.0), (16.6, 5.9), (10, 5.6), (4.0, 5.8), (6.3, 7.0)], [((10.4, 10), (11.4, 5)), ((5, 7.3), (18, 7.1))], 4)): glass(s, [q.difference(hole) for q in split(o, c, .26, k, .2)], 1.28, .36, .5, k, tilt=.03, lift=.14)
    spikes(s, [((9.4, 8.6), (13.6, 9.5), .35, .36), ((-5.4, 8.6), (-8.2, 9.3), .36, .4)]); s.now = "body"
    glass(s, split([(5.8, 5.2), (11, 5.6), (17.2, 5.0), (12.6, 3.2), (9.0, 2.8), (6.8, .8)], [((9.4, 7), (10.6, 1))], .24, 5, .2), 1.05, .4, .55, 9, tilt=.03)
    s.plate([(-1, 4.6, .1), (4.6, 4.6, .1), (4.9, 5.2, .1), (-.6, 5.2, .1)], [(0, 1.0, "glow"), (0, 1.3, "glow")]); spikes(s, [((-4, 4.9), (-9.2, 3.4), .6, .6)])
    s.now = "magazine"; s.plate([(-6.9, -4.9), (-5.0, -5.3), (-2, -5.6), (.2, -5.2), (-.8, -7.2), (-4.9, -8.6)], facet(0, 1.05, .7, .45), region="cap"); s.now = "body"; return s

def knife():
    import kit
    s = Sculpt(); kit.knife(s, ring="metal", trim="metal")
    # A vein of fire between two sheets of broken glass.
    s.plate([(4.6, 1.2), (9, 1.9), (15, 2.6), (22.4, 5.0), (16, .9), (9.6, -1.0), (4.6, -1.2)], rnd(0, .42, .2, "second", 3), region="crust")
    edge = [(4.0, 1.7), (6.6, 4.4), (8.6, 3.1), (11.8, 5.4), (14.0, 3.9), (18.2, 6.6), (27.0, 8.4), (22.0, 3.0), (17.4, -.4), (12, -2.4), (8.2, -2.0), (5.2, -5.2), (4.0, -1.6)]
    glass(s, split(edge, [((3.6, .9), (26, 4.9)), ((8.2, 4), (10.6, -3)), ((13, 6), (15.6, -2)), ((18.0, 7), (20.4, 0))], .36, 11, .3), .16, .42, .95, 4, tilt=.0, lift=.1)
    s.plate([(2.8, 3.4), (4.6, 1.6), (5.6, .2), (4.8, -1.6), (2.4, -4.4), (3.4, -1.2), (3.2, 1.2)], facet(0, .95, .5, .45), region="guard")
    s.lathe([(.8, .8), (.8, 1.3), (.66, 1.4), (.58, 1.3, "glow"), (0, 1.5, "glow")], (4.4, .1, 0), n=6, slot="metal")
    for a in (100, 180, 262): t = math.radians(a); spikes(s, [((-7.4 + 2.0 * math.cos(t), -.1 + 2.0 * math.sin(t)), (-7.4 + 4.3 * math.cos(t - .15), -.1 + 4.3 * math.sin(t - .15)), .55, .5)])
    return s

def veins(sculpt, n, long, w, seed):
    """Thin cracks with fire in them, all over the glass."""
    p = Pen(sculpt, seed); x0, y0, x1, y1 = (0, 0, 0, 0)
    p.on(G.box(-36, -16, 60, 17), .1).cracks(n, long, w).put(2); return p.done()
def art_rifle(): return veins(rifle(), 60, 2.6, .07, 5)
def art_pistol(): return veins(pistol(), 110, 1.5, .05, 6)
def art_knife(): return veins(knife(), 110, 1.5, .05, 7)
