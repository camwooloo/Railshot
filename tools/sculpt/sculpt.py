"""Sculpts the bodies of weapon skins: shapes from outlines with any slope, turned and bent parts, all in centimetres on the bench
(x ahead of the grip, y up, z to the right). Only the right half is made, the left one is its mirror image."""
import math, numpy as np
import shapely, shapely.geometry as G
from shapely.geometry.polygon import orient
import mapbox_earcut as earcut

SLOTS = ["main", "second", "metal", "dark", "accent", "glow", "leather"]

def line(points, closed=True, fine=.14):
    """Points to an outline. (x, y) is a sharp corner, (x, y, r) a round one, and (x, y, "s") a place that a smooth line runs through."""
    n = len(points); out = []
    smooth = lambda p: len(p) > 2 and p[2] == "s"
    P = [np.array(p[:2], float) for p in points]
    def tangent(i, side):
        if smooth(points[i]): return (P[(i + 1) % n] - P[i - 1]) / 2
        # A smooth line leaves a corner straight towards a place between its next two.
        j = (i + side) % n; k = (i + 2 * side) % n
        return side * ((P[j] - P[i]) * 1.5 - (P[k] - P[i - 0] if False else tangent_at(j)) * .5 * side)
    def tangent_at(j): return (P[(j + 1) % n] - P[j - 1]) / 2 if smooth(points[j]) else np.zeros(2)
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        if smooth(points[i]) or smooth(points[j]):
            a, b = P[i], P[j]; d = np.linalg.norm(b - a)
            ta = tangent(i, 1) if smooth(points[i]) else (b - a) * 1.5 - tangent_at(j) * .5
            tb = tangent(j, -1) if smooth(points[j]) else (b - a) * 1.5 - tangent_at(i) * .5
            m = max(3, int(d / (fine * 5)))
            for t in np.arange(m) / m: out.append(a * (2*t**3 - 3*t*t + 1) + ta * (t**3 - 2*t*t + t) + b * (3*t*t - 2*t**3) + tb * (t**3 - t*t))
        elif len(points[i]) > 2 and points[i][2] > 0 and (closed or i):
            r = points[i][2]; a, q, b = P[i - 1], P[i], P[j]; u, v = a - q, b - q; lu, lv = np.linalg.norm(u), np.linalg.norm(v); u, v = u / lu, v / lv
            half = math.acos(np.clip(u @ v, -1, 1)) / 2; c = min(r / max(math.tan(half), .05), lu * .48, lv * .48); m = 5
            for t in np.linspace(0, 1, m): out.append((q + u * c) * (1 - t) ** 2 + 2 * q * t * (1 - t) + (q + v * c) * t * t)
        else: out.append(P[i])
    if not closed: out.append(P[-1])
    return np.array(out)

def circle(x, y, r, n=48, a0=0, a1=math.tau): return [(x + r * math.cos(a), y + r * math.sin(a)) for a in np.linspace(a0, a1, n, endpoint=abs(a1 - a0 - math.tau) > 1e-6)]
def moon(x, y, r, dx, dy, r2, n=90):
    """The outline of a crescent: a circle without another one that is moved."""
    q = G.Point(x, y).buffer(r, n).difference(G.Point(x + dx, y + dy).buffer(r2, n)); return q
def star(x, y, r, inner, n=4, turn=0.0, every=None):
    p = []
    for i in range(n * 2):
        a = turn + math.pi * i / n; k = inner if i % 2 else (r if every is None or i // 2 % 2 == 0 else every); p.append((x + k * math.cos(a), y + k * math.sin(a)))
    return p

def rnd(z0, z1, r, slot="main", n=4, more=()):
    """A wall from z0 up to z1 whose edge is round."""
    p = [(0, z0, slot)]
    for a in np.linspace(0, math.pi / 2, n + 1): p.append((r * (1 - math.cos(a)), z1 - r + r * math.sin(a), slot))
    return p + [(r + d, z1 + h, s) for d, h, s in more]
def slope(z0, z1, wide, high, slot="main", n=6, hollow=.0, edge=.03, more=()):
    """A wall to z1, then a grind `wide` to z1 + high. hollow above 0 is ground hollow as a blade, below 0 it is full."""
    p = [(0, z0, slot), (0, z1 - edge, slot), (edge, z1, slot)]
    for t in np.linspace(0, 1, n + 1)[1:]:
        h = t + hollow * (t * t - t) if hollow >= 0 else t - hollow * (t - t * t)
        p.append((edge + (wide - edge) * t, z1 + high * h, slot))
    return p + [(wide + d, z1 + high + h, s) for d, h, s in more]

class Sculpt:
    def __init__(s): s.v, s.f, s.slot, s.part, s.count = [], [], [], [], 0; s.now = "body"; s.regions = []
    def add(s, v, f, slot):
        v = np.asarray(v, float).reshape(-1, 3); f = np.asarray(f, int).reshape(-1, 3)
        a = np.linalg.norm(np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]]), axis=1); ok = a > 1e-7; f = f[ok]
        slot = np.broadcast_to(np.asarray([SLOTS.index(slot)]) if isinstance(slot, str) else np.asarray(slot), (len(ok),))[ok]
        s.v.append(v); s.f.append(f + s.count); s.slot.append(slot); s.part += [s.now] * len(f); s.count += len(v)
    def plate(s, outline, profile, holes=(), field=None, back=None, tight=.02, region=None, rings=0):
        """A shape from its outline. The profile is a list of (how far inside, how high, colour from here on). field(x, y) is added to the
        height, for plates that lean or bend. back closes it at that height below its start. rings adds more steps on level ground, for a field."""
        # Nobody should see through a gap to the other half from behind: plates near the middle reach it, others get a back.
        if back is None and .0 < profile[0][1] < 1.3: profile = [(profile[0][0], 0, *profile[0][2:]), *profile[1:]]
        elif back is None and profile[0][1] > 0: back = 0
        q = outline if isinstance(outline, (G.Polygon, G.MultiPolygon)) else G.Polygon(line(outline))
        q = q.buffer(0)
        for h in holes: q = q.difference(h if isinstance(h, G.Polygon) else G.Polygon(line(h)).buffer(0))
        q = q.simplify(tight)
        if region is not None: s.regions.append((region, q))
        if rings:
            d, z, c = profile[-1]; profile = profile[:-1] + [(d + i * rings, z, c) for i in range(40)]
        F = field or (lambda x, y: np.zeros_like(x))
        rows = []; old = None
        for d, z, c in profile:
            p = old if old is not None and abs(d - rows[-1][0]) < 1e-9 else (q if d <= 0 else q.buffer(-d, join_style="mitre", mitre_limit=12).simplify(tight * .4))
            if p.is_empty: break
            rows.append((d, z, c, p)); old = p
        V, T, S = [], [], []; n = 0
        def put(v, t, c):
            nonlocal n
            v = np.asarray(v, float); v[:, 2] = np.maximum(0, v[:, 2] + F(v[:, 0], v[:, 1]) * (v[:, 2] > 0)); V.append(v); T.append(np.asarray(t, int).reshape(-1, 3) + n); S.extend([SLOTS.index(c)] * (len(t))); n += len(v)
        polys = lambda g: [orient(p) for p in (g.geoms if hasattr(g, "geoms") else [g]) if p.geom_type == "Polygon" and p.area > 1e-5]
        def flat(g, height, c, up=True):
            for p in polys(g):
                loops = [np.array(p.exterior.coords)[:-1]] + [np.array(h.coords)[:-1] for h in p.interiors]; xy = np.concatenate(loops)
                t = earcut.triangulate_float64(xy, np.cumsum([len(l) for l in loops]).astype(np.uint32)).reshape(-1, 3)
                a = xy[t]; area = (a[:, 1, 0] - a[:, 0, 0]) * (a[:, 2, 1] - a[:, 0, 1]) - (a[:, 2, 0] - a[:, 0, 0]) * (a[:, 1, 1] - a[:, 0, 1]); t = np.where((area > 0)[:, None] == up, t, t[:, ::-1])
                put(np.column_stack([xy, height(xy)]), t, c)
        for (d0, z0, c, p0), (d1, z1, _, p1) in zip(rows, rows[1:]):
            if p0 is p1:
                for p in polys(p0):
                    for l in [p.exterior] + list(p.interiors):
                        a = np.array(l.coords)[:-1]; m = len(a); i = np.arange(m); j = (i + 1) % m
                        t = np.concatenate([np.stack([i, j, j + m], 1), np.stack([i, j + m, i + m], 1)]); t = t if z1 > z0 else t[:, ::-1]
                        put(np.concatenate([np.column_stack([a, np.full(m, z0)]), np.column_stack([a, np.full(m, z1)])]), t, c)
            else:
                edge = p1.boundary
                flat(p0.difference(p1), lambda xy, e=edge: np.where(shapely.distance(shapely.points(xy), e) < 1e-4, z1, z0), c)
        # What is left of the last step, or of thin places that closed earlier.
        d, z, c, p = rows[-1]; flat(p, lambda xy: np.full(len(xy), z), c)
        if back is not None:
            flat(q, lambda xy: np.full(len(xy), rows[0][1] - back), rows[0][2], up=False)
            for p in polys(q):
                for l in [p.exterior] + list(p.interiors):
                    a = np.array(l.coords)[:-1]; m = len(a); i = np.arange(m); j = (i + 1) % m
                    put(np.concatenate([np.column_stack([a, np.full(m, rows[0][1] - back)]), np.column_stack([a, np.full(m, rows[0][1])])]), np.concatenate([np.stack([i, j, j + m], 1), np.stack([i, j + m, i + m], 1)]), rows[0][2])
        s.add(np.concatenate(V), np.concatenate(T), S); return q
    def grid(s, P, slot, closed=False):
        """A net of points, rows by columns."""
        P = np.asarray(P, float); r, c = P.shape[:2]; i = np.arange(r * c).reshape(r, c)
        j = np.roll(i, -1, 1) if closed else i[:, 1:]; i = i if closed else i[:, :-1]
        a, b, d, e = i[:-1], j[:-1], j[1:], i[1:]
        f = np.stack([np.stack([a, b, d], -1), np.stack([a, d, e], -1)], 2).reshape(-1, 3)
        slot = slot if isinstance(slot, str) else np.repeat([SLOTS.index(x) for x in slot], a.shape[1] * 2)
        s.add(P.reshape(-1, 3), f, slot)
    def lathe(s, profile, at, axis="z", n=40, half=False, tilt=None, slot="metal"):
        """Turned around an axis. The profile is a list of (radius, how far along, colour from here on). half leaves out what is left of the middle."""
        rows, cols = [], []
        for q in profile: rows.append(q[:2]); cols.append(q[2] if len(q) > 2 else slot)
        a = np.linspace(0, math.pi, n // 2 + 1) if half else np.linspace(0, math.tau, n, endpoint=False)
        P = np.array([[(r * math.cos(t), r * math.sin(t), h) for t in a] for r, h in rows])
        if axis == "x": P = np.stack([P[..., 2], P[..., 0], P[..., 1]], -1)
        elif axis == "y": P = np.stack([P[..., 1], P[..., 2], P[..., 0]], -1)
        if tilt is not None: P = P @ np.asarray(tilt).T
        s.grid(P + np.asarray(at, float), cols[:-1], closed=not half)
    def ring(s, at, R, r, slot="accent", tilt=None, n=44, m=7, flat=1.0, axis="z"):
        s.lathe([(R + r * math.cos(t), r * flat * math.sin(t)) for t in np.linspace(0, math.tau, m + 1)], at, axis, n, tilt=tilt, slot=slot)
    def ball(s, at, r, slot="main", n=20, squash=1.0): s.lathe([(r * math.sin(t), -r * squash * math.cos(t)) for t in np.linspace(.0, math.pi, n // 2 + 1)], at, "z", n, slot=slot)
    def tube(s, path, r, slot="accent", m=8, flat=1.0):
        """A rod along points in space. r may be one number or one for each point, and it ends in a point where r is 0."""
        p = np.asarray(path, float); r = np.broadcast_to(r, (len(p),)); t = np.gradient(p, axis=0); t /= np.linalg.norm(t, axis=1)[:, None]
        up = np.array([0, 0, 1.0]); a = np.cross(up, t); a /= np.maximum(np.linalg.norm(a, axis=1), 1e-6)[:, None]; b = np.cross(t, a)
        k = np.linspace(0, math.tau, m, endpoint=False); s.grid([[p[i] + r[i] * (a[i] * math.cos(q) + b[i] * math.sin(q) * flat) for q in k] for i in range(len(p))], slot, closed=True)
    def screw(s, x, y, z, r=.34, slot="metal", high=.14):
        s.lathe([(r * 1.3, z - .05, "dark"), (r * 1.3, z + .01, "dark"), (r, z + .01), (r, z + high * .7), (r * .86, z + high), (r * .5, z + high), (r * .5, z + high * .1, "dark"), (0, z + high * .1, "dark")], (x, y, 0), n=12, slot=slot)
    def done(s): return np.concatenate(s.v), np.concatenate(s.f), np.concatenate(s.slot), np.array(s.part)

def turned(x=0, y=0):
    """Leaned around the x and y axes, in degrees."""
    x, y = math.radians(x), math.radians(y); cx, sx, cy, sy = math.cos(x), math.sin(x), math.cos(y), math.sin(y)
    return np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]) @ np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
