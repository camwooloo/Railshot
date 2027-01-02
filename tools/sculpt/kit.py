"""What most sculpts share: rims, feathers, wrapped handles, the insides of a pistol, a knife or a rifle, and a pen for engraved lines."""
import math, numpy as np
import shapely.geometry as G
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
