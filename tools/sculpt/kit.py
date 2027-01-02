"""What most sculpts share: rims, feathers, wrapped handles, the insides of a pistol, a knife or a rifle, and a pen for engraved lines."""
import math, numpy as np
import shapely.geometry as G, shapely.ops as ops
from sculpt import *

def lean(x0, y0, ax=0, ay=0, bend=0): return lambda x, y: (x - x0) * ax + (y - y0) * ay - bend * (y - y0) ** 2
def rim(z0, z1, r=.16, wide=.2, deep=.14, edge="accent", floor="second", dome=0, steps=5, gap=.25, wall=None):
    """A raised rim around a sunk floor, which may be arched. The wall below it has the colour of the floor, as the player mostly looks at it from above."""
    p = [(0, z0, wall or floor)] + rnd(max(z0, z1 - r * 1.7), z1, r, edge, 3) + [(r + wide, z1, edge), (r + wide + .05, z1 - deep, floor)]; d = r + wide + .05
    return p + [(d + gap * i, z1 - deep + dome * (1 - (1 - min(1, i / steps)) ** 2), floor) for i in range(1, steps + 1)]
def blade(z0, z1, high, wide=.9, edge="accent", slot="main", steps=5, band=.12, full=.6, line=True):
    """A bright edge, a full slope, a fine line of the edge's colour and the slope again: for feathers, petals and fins."""
    p = [(0, z0, slot), (0, max(z0, z1 - .14), edge), (0, z1, edge), (.05, z1 + .07, edge), (band, z1 + .07, edge), (band + .04, z1 + .01, slot)]
    a = band + .04; m = a + wide * .42; g = lambda t: t + full * (t - t * t)
    p += [(a + (m - a) * t, z1 + high * .42 * g(t), slot) for t in np.linspace(0, 1, 4)[1:]]; z = z1 + high * .42
    if line: p[-1] = (m, z, edge); p.append((m + .06, z - .07, slot)); m += .06; z -= .07
    return p + [(m + (wide - wide * .42) * t, z + (z1 + high - z) * g(t), slot) for t in np.linspace(0, 1, steps)[1:]]
def facet(z0, z1, wide, high, slot="main", edge=None, line=.0):
    """One flat slant up to a ridge or a level top: hard, as cut stone or folded paper."""
    e = edge or slot
    return [(0, z0, e), (0, z1, e), (.05, z1 + .05, e)] + ([(.05 + line, z1 + .05, e)] if line else []) + [(.06 + line, z1 + .05, slot), (wide, z1 + high, slot)]

def wrap(s, top=4.6, long=10.4, slot="leather", wire="accent", wires=7, back=3.1, deep=2.25, wide=1.28, waves=True):
    """A handle that fills the palm, wound with a band and wire."""
    rows = []; n = 44
    for t in np.linspace(0, 1, n):
        cx, cy = -.3 - back * t - .5 * math.sin(t * 3.1), top - long * t; w = .05 * math.sin(t * 44) if waves else 0; d = deep + .35 * math.sin(t * 5.2 + .6) + .35 * t + w; z = wide + .14 * math.sin(t * 4.4) + w
        rows.append([(cx + d * abs(math.cos(a)) ** .9 * np.sign(math.cos(a)), cy - .22 * d * math.cos(a), z * math.sin(a) ** .8 if 0 < a < math.pi - 1e-6 else 0) for a in np.linspace(0, math.pi, 19)])
    s.grid(np.array(rows), slot)
    if wire:
        for k in range(wires): s.tube([np.array(q) for q in rows[3 + k * 6]], .07, wire, 5)
    return rows
def slotted(s, at, z, n, step, way=(.3, 1.3), wide=.3, slot="metal", high=.3, r=.1):
    """A group of slanted ribs."""
    x, y = at
    for i in range(n): o = x + i * step; s.plate([(o, y), (o + wide, y), (o + wide + way[0], y + way[1]), (o + way[0], y + way[1])], rnd(z, z + high, r, slot, 2))

def pistol(s, barrel="metal", frame="dark", slide="metal", trim="accent", guard=True):
    """The insides: a barrel, the frame with its rails, the core of the slide, sights and the magazine. The barrel runs at 7.3 to 14.3."""
    A = 7.3
    s.lathe([(.82, 2), (.82, 13.4), (1.0, 13.5, trim), (1.0, 14.0, trim), (.86, 14.2, trim), (.56, 14.3, "dark"), (.46, 14.1, "dark"), (.46, 11, "dark"), (0, 11)], (0, A, 0), "x", 30, True, slot=barrel)
    s.plate([(1.8, 6.3), (6.1, 6.3), (6.1, 8.65, .2), (1.8, 8.65, .2)], rnd(0, .98, .12, barrel, 3)); s.plate([(2.5, 7.35, .1), (4.9, 7.35, .1), (4.7, 7.6, .1), (2.7, 7.6, .1)], rnd(.9, 1.05, .05, trim, 2))
    s.plate([(-6.4, 4.9, .6), (-6.5, 5.95, .2), (12.7, 5.95, .2), (13.4, 5.5, .2), (12.2, 4.0, .5), (10.5, 3.9, .1), (10.3, 4.35, .1), (9.7, 4.35, .1), (9.5, 3.9, .1), (8.8, 3.9, .1), (8.6, 4.35, .1), (8.0, 4.35, .1), (7.8, 3.9, .1), (-3.6, 3.9, .6)], rnd(0, 1.26, .26, frame, 4, more=[(.3, 0, frame), (.34, -.07, "dark"), (.44, -.07, "dark"), (.48, 0, frame)]), region="frame")
    s.now = "action"
    s.plate([(-5.9, 6.0, .2), (-5.9, 8.5, .5), (2.0, 8.6, .1), (2.2, 7.5, .2), (5.6, 7.5, .2), (5.9, 8.6, .1), (12.9, 8.5, .5), (13.3, 6.0, .2)], rnd(0, 1.12, .2, slide, 3), region="slide")
    s.now = "body"
def sights(s, slot="accent", back=-4.0, front=11.6, base=8.7):
    """Iron sights to look through at 9.75. They ride on the slide."""
    old, s.now = s.now, "action"
    s.plate([(back - .7, base, .1), (back + .8, base, .1), (back + .45, 9.75, .1), (back - .55, 9.85, .12)], [(0, .28, slot), (0, .78, slot), (.08, .88, slot)], back=.0)
    s.plate([(back - .7, base), (back + .8, base), (back + .7, base + .4), (back - .6, base + .4)], rnd(0, .86, .08, slot, 2)); s.plate([(front - .9, base - .2), (front + .8, base - .2), (front + .2, 9.75, .08), (front - .15, 9.75, .08)], rnd(0, .2, .06, slot, 2))
    s.ball((back - .62, 9.45, .55), .1, "glow", 8); s.ball((front - .28, 9.5, 0), .11, "glow", 8); s.now = old
def clip(s, case="dark", cap="metal", low=-7.4):
    """The magazine of a pistol, which fills the handle from inside."""
    old, s.now = s.now, "magazine"
    s.plate([(-1.9, 3.2, .2), (.6, 3.2, .2), (-.9, -1.5, "s"), (-2.2, -6.9), (-4.7, -6.3), (-3.1, -1.5, "s")], rnd(0, .92, .2, case, 3))
    s.now = old

def rifle(s, barrel="metal", chassis="dark", frame="metal", trim="accent", coils=True, well="dark", muzzle=True):
    """The insides of a long weapon: barrel (7.9 high, ending at 56), chassis with a window, the lower frame with the well, the port with its bolt, and the rail."""
    A = 7.9
    s.lathe([(1.15, 14), (1.15, 20), (1.0, 20.2), (1.0, 33), (.86, 33.3), (.86, 47.5)], (0, A, 0), "x", 28, True, slot=barrel)
    if coils:
        for x in np.arange(21, 33, 1.5): s.lathe([(.98, x), (1.1, x + .1), (1.16, x + .25), (1.16, x + .65), (1.1, x + .8), (.98, x + .9)], (0, A, 0), "x", 28, True, slot="dark")
    if muzzle: s.lathe([(.86, 46.6), (1.3, 46.8), (1.42, 47.1), (1.42, 48.4), (1.12, 48.7, "dark"), (1.12, 49.3, "dark"), (1.42, 49.6), (1.42, 50.9), (1.12, 51.2, "dark"), (1.12, 51.8, "dark"), (1.42, 52.1), (1.42, 54.6, trim), (1.3, 55.6, trim), (1.0, 56, trim), (.7, 55.9, "dark"), (.6, 55.4, "dark"), (.6, 51, "dark"), (0, 51)], (0, A, 0), "x", 30, True, slot=barrel)
    s.plate([(-9.2, 5.2, .5), (-9.8, 9.4, .8), (-8, 10.5, .5), (19, 10.5, .3), (20.5, 8.8, .3), (19.6, 5.2, .4), (17, 4.2, .4), (7.6, 4.0, .4), (-2, 4.3, .8)], rnd(0, 1.15, .28, chassis))
    s.plate([(-7.6, 6.4, .3), (-6.4, 4.6, .8), (-2, 4.1, .6), (7.4, 3.9, .5), (8.7, .9, .3), (9.6, .5, .2), (16.0, .5, .3), (17.4, 3.1, .6), (21, 4.3, .3), (19.6, 6.0, .3), (9, 6.3, .5), (4, 5.4, 1)], rnd(.4, 1.5, .3, frame, more=[(.5, 0, frame), (.54, -.07, "dark"), (.64, -.07, "dark"), (.68, 0, frame)]), region="frame")
    s.plate([(9.0, 1.6, .2), (9.9, .0, .2), (15.9, .0, .2), (17.2, 2.9, .5), (15.3, 4.6, .3), (10, 4.6, .4)], rim(1.2, 1.95, .2, .22, .18, frame, well, 0), region="well")
    s.plate([(-7.6, 10.3, .2), (20, 10.3, .2), (21.6, 10.6, .1), (20.4, 11.15, .2), (-7.4, 11.15, .3)], rnd(0, .95, .16, "dark", 3))
    for i in range(20):
        if not 1 < i < 9: s.plate([(-7 + i * 1.34, 11.0), (-6.25 + i * 1.34, 11.0), (-6.35 + i * 1.34, 11.48), (-6.9 + i * 1.34, 11.48)], rnd(0, .92, .14, "dark", 2))
    for p in ((-6.4, 5.5, 1.46, .34), (5.2, 4.75, 1.46, .34), (18.5, 5.1, 1.46, .34), (8.1, 5.2, 1.46, .26)): s.screw(*p)
PORT = [(3.0, 7.8, .35), (9.3, 7.8, .2), (10.4, 9.35, .25), (3.6, 9.5, .5)]
def port(s, z=1.2, frame="metal", bolt="metal", knob="accent", light=True):
    """Where the cases come out, with the bolt that moves in it. Plates over it need PORT as a hole."""
    s.plate([(2.6, 7.45, .5), (9.6, 7.45, .3), (11.1, 9.55, .3), (3.4, 9.85, .7)], rnd(z, z + .82, .14, frame, 3), holes=[PORT]); old, s.now = s.now, "action"; d = z - 1.2
    s.plate([(3.2, 7.9, .2), (9.1, 7.9, .2), (10.1, 9.3, .2), (3.7, 9.4, .4)], rnd(.9, 1.5 + d, .25, bolt, 3))
    for i in range(5): s.plate([(3.9 + i * .62, 8.0), (4.2 + i * .62, 8.0), (4.6 + i * .62, 9.3), (4.3 + i * .62, 9.3)], rnd(1.4 + d, 1.62 + d, .1, bolt, 2))
    s.lathe([(.55, 1.4 + d), (.55, 1.9 + d), (.42, 2.05 + d), (.42, 2.3 + d), (.66, 2.5 + d), (.72, 2.8 + d), (.6, 3.05 + d), (.25, 3.12 + d), (.2, 3.0 + d, "glow" if light else knob), (0, 3.05 + d, "glow" if light else knob)], (8.5, 8.6, 0), n=20, slot=knob); s.now = old
def scope(s, body="metal", trim="accent", inside="dark", ring=True):
    """The foot of the sight and its ring, which one looks through at 14.4."""
    s.plate([(-2.4, 11.1, .2), (3.9, 11.1, .2), (2.9, 12.2, .4), (-1.2, 12.3, .5)], rnd(0, 1.15, .22, body, 3, more=[(.3, 0, body), (.34, -.06, "dark")])); s.screw(.9, 11.65, 1.1, .3)
    if ring:
        s.lathe([(1.5, -1.1), (1.72, -1.2, trim), (1.9, -1.0, trim), (1.9, -.7, body), (1.78, -.55, inside), (1.78, .55, inside), (1.9, .7, trim), (1.9, 1.0, trim), (1.72, 1.2, trim), (1.5, 1.1, inside), (1.45, 0, inside), (1.5, -1.1, inside)], (.6, 14.4, 0), "x", 48, True)
        s.ball((.6, 14.4, 0), .07, "glow", 8)
CASE = [(9.9, 4.2), (15.4, 4.2), (15.7, -2, "s"), (18.2, -8, "s"), (22.6, -13.6), (15.0, -12.3, .4), (11.6, -6.4, "s"), (10.2, -1, "s")]
VIAL = [(12.1, -.4, .4), (13.5, -.4, .4), (14.0, -4.0, "s"), (15.9, -9.1, .3), (14.9, -9.9, .3), (12.6, -4.6, "s")]
def case(s, slot="dark", trim="accent", foot="metal", vial=True, bars=4, outline=None):
    """The curved magazine, with a window full of light."""
    s.now = "magazine"; s.plate(outline or CASE, rnd(0, 1.18, .3, slot, 4), holes=[VIAL] if vial else [], region="magazine")
    if vial:
        s.plate(VIAL, [(0, .55, "glow"), (.3, .75, "glow"), (.5, .8, "glow")]); s.plate(G.Polygon(line(VIAL)).buffer(.28), rnd(1.0, 1.36, .12, trim, 3), holes=[VIAL])
        for i in range(bars): t = (i + 1) / (bars + 1); x, y = 12.75 + 2.7 * t ** 1.6, -.4 - 9.3 * t; s.tube([(x - .9, y + .22, 1.05), (x + .95, y - .22, 1.05)], .13, trim, 6)
    if foot: s.plate([(14.2, -11.2), (20.2, -12.1, "s"), (23.4, -14.4), (14.6, -13.6, .5)], rnd(0, 1.36, .25, foot, 3))
    s.now = "body"
def shards(s, list, slot="main", high=.55, wide=.7, z=1.5, edge=None, line=0.0, field=None, name="shard", tight=.02):
    """Several facetted pieces. Each is (outline, and how much higher it lies)."""
    for i, (o, d) in enumerate(list): s.plate(o, facet(max(0, z + d - .9), z + d, wide, high, slot, edge, line), field=field, region=f"{name}{i}", tight=tight)

def knife(s, slot="leather", core="dark", ring="metal", trim="accent", wires=8, loop=True):
    """A handle along x with a swell for the palm, and the ring that it turns on."""
    rows = []; n = 46
    for t in np.linspace(0, 1, n):
        x = -5.5 + 9.6 * t; w = .05 * math.sin(t * 46); h = 1.18 + .32 * math.sin(t * 5.3 + .1) ** 2 + .28 * math.sin(t * math.pi) + w; z = .86 + .2 * math.sin(t * math.pi) + w; c = -.02 - .16 * math.sin(t * 6)
        rows.append([(x + .22 * math.cos(a), c + h * math.cos(a), z * abs(math.sin(a)) ** .8 if 0 < a < math.pi - 1e-6 else 0) for a in np.linspace(0, math.pi, 19)])
    s.grid(np.array(rows), slot)
    for k in range(wires): s.tube([np.array(q) for q in rows[3 + k * (n - 6) // max(1, wires - 1)]], .065, trim, 5)
    for x, r in ((-5.5, 1.24), (4.0, 1.5)):
        s.grid([[(x + d, -.05 + (r + o) * math.cos(a), (r * .78 + o) * math.sin(a)) for a in np.linspace(0, math.pi, 17)] for d, o in ((-.5, -.3), (-.5, .0), (-.42, .1), (-.2, .1), (-.14, .0), (.14, .0), (.2, .1), (.42, .1), (.5, 0), (.5, -.3))], [trim] * 3 + [core] * 3 + [trim] * 3)
    if loop: s.ring((-7.4, -.1, 0), 1.9, .42, ring, None, 44, 10)
    return rows

class Pen:
    """Engraved lines, drawn on a picture of the whole weapon from the side: 0 inlaid with the accent, 1 cut in, 2 shining."""
    def __init__(s, sculpt, seed=7, K=84):
        from PIL import Image
        from finish import LOW, HIGH
        s.K, s.lo, s.hi = K, LOW, HIGH; s.size = int((HIGH[0] - LOW[0]) * K), int((HIGH[1] - LOW[1]) * K); s.pic = [Image.new("L", s.size) for _ in range(3)]; s.r = np.random.default_rng(seed); s.regions = dict(sculpt.regions)
    def px(s, p): return [((x - s.lo[0]) * s.K, (s.hi[1] - y) * s.K) for x, y in p]
    def on(s, region, inside=.3):
        from PIL import Image, ImageDraw
        q = s.regions[region] if isinstance(region, str) else region; s.q = q.buffer(-inside, join_style="mitre"); s.mask = Image.new("L", s.size); d = ImageDraw.Draw(s.mask)
        for g in (s.q.geoms if hasattr(s.q, "geoms") else [s.q]):
            if g.is_empty: continue
            d.polygon(s.px(g.exterior.coords), fill=255)
            for h in g.interiors: d.polygon(s.px(h.coords), fill=0)
        s.clear(); return s
    def clear(s):
        from PIL import Image, ImageDraw
        s.im = Image.new("L", s.size); s.d = ImageDraw.Draw(s.im)
    def line(s, p, w=.07, v=255): s.d.line(s.px(p), fill=v, width=max(1, round(w * s.K)), joint="curve"); return s
    def smooth(s, p, w=.07, closed=False): return s.line(list(map(tuple, line([(*q, "s") for q in p], closed))), w)
    def area(s, p, v=255): s.d.polygon(s.px(p), fill=v); return s
    def dot(s, x, y, r, v=255): a, b = s.px([(x - r, y + r), (x + r, y - r)]); s.d.ellipse([*a, *b], fill=v); return s
    def circle(s, x, y, r, w=.06): return s.line(circle(x, y, r, 120) + [(x + r, y)], w)
    def edge(s, d, w=.06):
        e = s.q.buffer(-d, join_style="mitre", mitre_limit=12) if d else s.q
        for g in (e.geoms if hasattr(e, "geoms") else [e]):
            if not g.is_empty: s.line(list(g.exterior.coords), w)
        return s
    def put(s, *to):
        from PIL import Image
        got = np.minimum(np.asarray(s.im), np.asarray(s.mask))
        for i in to: s.pic[i].paste(Image.fromarray(np.maximum(np.asarray(s.pic[i]), got)))
        s.clear(); return s
    def signs(s, x, y, n, h=.34):
        """Small signs of no language."""
        for i in range(n):
            for _ in range(3): a, b = s.r.integers(0, 3, 2), s.r.integers(0, 3, 2); s.line([(x + i * .42 + a[0] * .12, y + a[1] * h / 2), (x + i * .42 + b[0] * .12, y + b[1] * h / 2)], .04)
        return s
    def sky(s, x, y, rs):
        """Orbits with planets and marks."""
        for i, R in enumerate(rs):
            s.circle(x, y, R, .085 if i % 3 == 0 else .045)
            if i % 3 == 0: s.circle(x, y, R + .16, .03)
            if i % 2:
                for k, a in enumerate(np.linspace(0, math.tau, int(R * 9), endpoint=False)): q = R + (.28 if k % 5 == 0 else .15); s.line([(x + math.cos(a) * R, y + math.sin(a) * R), (x + math.cos(a) * q, y + math.sin(a) * q)], .035)
            for a in s.r.uniform(0, math.tau, 3): s.dot(x + math.cos(a) * R, y + math.sin(a) * R, s.r.uniform(.1, .2))
        return s
    def spots(s, n, gap):
        """Places inside the region that keep away from each other."""
        x0, y0, x1, y1 = s.q.bounds; p = []; room = s.q.buffer(-.1)
        for _ in range(4000):
            q = np.array([s.r.uniform(x0, x1), s.r.uniform(y0, y1)])
            if room.contains(G.Point(q)) and all(np.linalg.norm(q - o) > gap for o in p): p.append(q)
            if len(p) >= n: break
        return p
    def chart(s, n, gap=.95, k=1.0):
        """Stars that are joined to pictures."""
        p = s.spots(n, gap)
        for i, a in enumerate(p):
            for j in sorted(range(len(p)), key=lambda j: np.linalg.norm(p[j] - a))[1:2 + i % 2]: b = p[j]; u = (b - a) / max(np.linalg.norm(b - a), 1e-6); s.line([a + u * .26, b - u * .26], .035)
            r = s.r.choice([.2, .28, .42]) * k; s.area(star(*a, r, r * .2, 4, math.pi / 2))
        for q in s.spots(n * 5, .1): s.dot(*q, s.r.uniform(.02, .045))
        return s
    def cracks(s, n, long=2.5, w=.06, step=.35):
        """Cracks that run and split."""
        for a in s.spots(n, long * .8):
            todo = [(np.array(a), s.r.uniform(0, math.tau), long, w)]
            while todo:
                p, d, l, k = todo.pop(); pts = [p]
                while l > 0:
                    d += s.r.normal(0, .45); p = p + np.array([math.cos(d), math.sin(d)]) * step; pts.append(p); l -= step
                    if s.r.random() < .22 and l > step: todo.append((p, d + s.r.choice([-1, 1]) * .9, l * .7, k * .7))
                for i, (q, e) in enumerate(zip(pts, pts[1:])): s.line([q, e], max(.022, k * (1 - .7 * i / len(pts))))
        return s
    def done(s):
        from PIL import ImageFilter
        return np.dstack([np.asarray(p.filter(ImageFilter.GaussianBlur(1.0)), np.float32) / 255 for p in s.pic])

lin = lambda h: tuple((int(h[i:i + 2], 16) / 255) ** 2.2 for i in (1, 3, 5))
def paints(main, second, metal, dark, accent, glow, leather="#32211a", kinds=None, smooth=("main",), coat=("second",)):
    """The colours for a picture, and what each paint is made of (kinds), which goes into the baked pictures too."""
    usual = dict(main="ivory", second="enamel", metal="steel", dark="steel", accent="gold", glow="glow", leather="leather"); usual.update(kinds or {}); out = {}
    for n, c in dict(main=main, second=second, metal=metal, dark=dark, accent=accent, glow=glow, leather=leather).items():
        k = usual[n]; out[n] = dict(color=lin(c), gold=lin(accent), kind=k, metal=1.0 if k in ("steel", "gold") else 0.0, coat={"enamel": 1.0, "ivory": .25, "ice": 1.0, "jade": .8, "lacquer": 1.0}.get(k, 0.0))
    out["glow"].update(light=lin(glow), shine=7.0); return out

def dome(s, o, z, high, wide, slot="main", holes=(), name=None, step=.62, foot=.1):
    """A skin as smooth as a pebble over an outline: it rises from its edge within `wide` and has no folds where the outline turns."""
    from scipy.spatial import Delaunay; from scipy.ndimage import distance_transform_edt, gaussian_filter, map_coordinates; from PIL import Image, ImageDraw
    g = o if isinstance(o, G.base.BaseGeometry) else G.Polygon(line(o)); g = g.difference(ops.unary_union([h if isinstance(h, G.base.BaseGeometry) else G.Polygon(line(h)) for h in holes])) if len(holes) else g
    if hasattr(g, "geoms"): g = max(g.geoms, key=lambda q: q.area)
    K = 22; x0, y0, x1, y1 = g.bounds; x0 -= 1; y0 -= 1; size = (int((x1 - x0 + 1) * K), int((y1 - y0 + 1) * K)); im = Image.new("L", size); d = ImageDraw.Draw(im); px = lambda c: [((x - x0) * K, (y - y0) * K) for x, y in c]
    d.polygon(px(g.exterior.coords), fill=1); [d.polygon(px(h.coords), fill=0) for h in g.interiors]
    t = np.minimum(distance_transform_edt(np.array(im)) / K / wide, 1); h = gaussian_filter(np.sin(t * math.pi / 2) ** .8, wide * .22 * K)
    edges = [g.exterior, *g.interiors]; B = []
    for e in edges: n = max(8, int(e.length / (step * .5))); c = {round(e.project(G.Point(p)), 3) for p in e.simplify(.03).coords[:-1]}; B += [[e.interpolate(q).coords[0] for q in sorted(c | {round(i / n * e.length, 3) for i in range(n) if all(abs(i / n * e.length - j) > step * .25 for j in c)})]]
    b = np.array([p for e in B for p in e]); inner = []
    for i, r in enumerate((.36, .85)):
        q = g.buffer(-r * step);
        for p in (q.geoms if hasattr(q, "geoms") else [q]):
            if not p.is_empty: inner += [e.interpolate(j / m, True).coords[0] for e in (p.exterior, *p.interiors) for m in [max(6, int(e.length / (step * (.5 + .3 * i))))] for j in range(m)]
    q = g.buffer(-1.25 * step); inner += [(x + (j % 2) * step / 2, y) for j, y in enumerate(np.arange(y0, y1 + 1, step * .87)) for x in np.arange(x0, x1 + 1, step) if q.contains(G.Point(x + (j % 2) * step / 2, y))]
    P = np.array([*b, *inner]); T = Delaunay(P).simplices; inside = g.buffer(.004); T = T[[inside.contains(G.Point(*P[a].mean(0))) for a in T]]; e1, e2 = P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]; c = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]; T = T[np.abs(c) > 1e-5]; c = c[np.abs(c) > 1e-5]; T[c < 0] = T[c < 0][:, ::-1]
    H = z + high * map_coordinates(h, [(P[:, 1] - y0) * K, (P[:, 0] - x0) * K], order=1); H[:len(b)] = z - foot
    s.add(np.column_stack([P, H]), T, slot)
    if name: s.regions.append((name, g))
