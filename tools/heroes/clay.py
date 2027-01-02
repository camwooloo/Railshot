"""Clay for sculpting heroes in code: shapes as distances, pressed into each other, and turned into light, painted parts for the engine.

Metres, Y up, looking towards +Z, left is +X. A part is a function `f(x, y, z)` compiled by numba that gives the distance to its skin,
below 0 inside. Everything else (triangles, places in the picture, fine directions, shade in gaps, worn edges, dabs of paint) follows from it."""
import math, numpy as np, numba as nb
from numba import njit, prange

fast = dict(fastmath=True, cache=True)
inl = dict(fastmath=True, cache=True, inline="always")

# Shapes

@njit(**inl)
def smin(a, b, k):
    """Joined, with a soft fillet of about k metres."""
    h = max(k - abs(a - b), 0.0) / k
    return min(a, b) - h * h * k * 0.25
@njit(**inl)
def smax(a, b, k):
    h = max(k - abs(a - b), 0.0) / k
    return max(a, b) + h * h * k * 0.25
@njit(**inl)
def clamp(x, a, b): return a if x < a else b if x > b else x
@njit(**inl)
def step(a, b, x):
    t = clamp((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)
@njit(**inl)
def mix(a, b, t): return a + (b - a) * t
@njit(**inl)
def ball(x, y, z, r): return math.sqrt(x * x + y * y + z * z) - r
@njit(**inl)
def egg(x, y, z, a, b, c):
    k0 = math.sqrt((x / a) ** 2 + (y / b) ** 2 + (z / c) ** 2)
    k1 = math.sqrt((x / (a * a)) ** 2 + (y / (b * b)) ** 2 + (z / (c * c)) ** 2)
    return k0 * (k0 - 1.0) / max(k1, 1e-6) if k0 > 1e-4 else -min(a, b, c)
@njit(**inl)
def brick(x, y, z, a, b, c, r):
    """A box of half sizes a, b, c with edges rounded by r."""
    x, y, z = abs(x) - a + r, abs(y) - b + r, abs(z) - c + r
    return math.sqrt(max(x, 0) ** 2 + max(y, 0) ** 2 + max(z, 0) ** 2) + min(max(x, y, z), 0.0) - r
@njit(**inl)
def bone(x, y, z, ax, ay, az, bx, by, bz, r0, r1):
    """A round stick from a to b that goes from one thickness to the other."""
    px, py, pz = x - ax, y - ay, z - az
    dx, dy, dz = bx - ax, by - ay, bz - az
    t = clamp((px * dx + py * dy + pz * dz) / (dx * dx + dy * dy + dz * dz), 0.0, 1.0)
    return math.sqrt((px - dx * t) ** 2 + (py - dy * t) ** 2 + (pz - dz * t) ** 2) - (r0 + (r1 - r0) * t)
@njit(**fast)
def stick(x, y, z, a, b, r0, r1):
    """The same between two points."""
    return bone(x, y, z, a[0], a[1], a[2], b[0], b[1], b[2], r0, r1)
@njit(**fast)
def tuft(x, y, z, a, b, c, r0, r1, r2, cut=5.0, flat=1.0):
    """A lock of hair from a past b to c, with grooves along it. `flat` below 1 is thinner from front to back."""
    best, k = 9.0, 0.0
    for s in (0, 1):
        p, q, ra, rb = (a, b, r0, r1) if s == 0 else (b, c, r1, r2)
        dx, dy, dz = q[0] - p[0], q[1] - p[1], q[2] - p[2]
        l = math.sqrt(dx * dx + dy * dy + dz * dz); dx, dy, dz = dx / l, dy / l, dz / l
        px, py, pz = x - p[0], y - p[1], z - p[2]
        t = px * dx + py * dy + pz * dz; u = clamp(t, 0.0, l)
        px, py, pz = px - dx * u, py - dy * u, pz - dz * u
        # Across the lock: one way lies flat, the other looks forward.
        m = math.sqrt(dx * dx + dy * dy) + 1e-9
        f = (px * -dy + py * dx) / m
        g = math.sqrt(max(px * px + py * py + pz * pz - f * f, 0.0))
        r = ra + (rb - ra) * u / l
        d = math.sqrt(f * f + (g / flat) ** 2) - r * (1 + .10 * math.cos(cut * math.atan2(g, f)) * step(0, .004, r))
        if s == 0: best = d
        else: best = smin(best, d, .5 * r1 + 1e-4)
    return best
@njit(**fast)
def table(t, k, y):
    """A smooth curve through the rows of a table, whose first column rises."""
    n = len(t)
    if y <= t[0, 0]: return t[0, k]
    if y >= t[n - 1, 0]: return t[n - 1, k]
    i = 0
    while t[i + 1, 0] < y: i += 1
    h = t[i + 1, 0] - t[i, 0]; u = (y - t[i, 0]) / h
    m0 = (t[i + 1, k] - t[i - 1, k]) / (t[i + 1, 0] - t[i - 1, 0]) * h if i > 0 else t[i + 1, k] - t[i, k]
    m1 = (t[i + 2, k] - t[i, k]) / (t[i + 2, 0] - t[i, 0]) * h if i + 2 < n else t[i + 1, k] - t[i, k]
    return (2*u**3 - 3*u*u + 1) * t[i, k] + (u**3 - 2*u*u + u) * m0 + (3*u*u - 2*u**3) * t[i + 1, k] + (u**3 - u*u) * m1
@njit(**inl)
def along(x, y, z, ax, ay, az, bx, by, bz):
    """How far along from a to b, from 0 to 1."""
    dx, dy, dz = bx - ax, by - ay, bz - az
    return clamp(((x - ax) * dx + (y - ay) * dy + (z - az) * dz) / (dx * dx + dy * dy + dz * dz), 0.0, 1.0)
@njit(**inl)
def can(x, y, z, r, h, e):
    """A standing cylinder of half height h with edges rounded by e."""
    a, b = math.sqrt(x * x + z * z) - r + e, abs(y) - h + e
    return min(max(a, b), 0.0) + math.sqrt(max(a, 0) ** 2 + max(b, 0) ** 2) - e
@njit(**inl)
def ring(x, y, z, r, t):
    """Lies flat around Y."""
    q = math.sqrt(x * x + z * z) - r
    return math.sqrt(q * q + y * y) - t
@njit(**inl)
def spin(a, b, angle):
    c, s = math.cos(angle), math.sin(angle)
    return a * c + b * s, b * c - a * s
@njit(**inl)
def near(d, e): return math.exp(-(d / e) ** 2)
@njit(**inl)
def wave(x):
    """Ridges that are round above and narrow below, as folds are: 0 to 1."""
    s = abs(math.sin(x))
    return math.sqrt(s)

@njit(**inl)
def luck(i, j, k):
    n = (i * 374761393 + j * 668265263 + k * 1274126177) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1103515245) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFFFF) / 16777215.0
@njit(**fast)
def cloud(x, y, z):
    i, j, k = math.floor(x), math.floor(y), math.floor(z)
    f, g, h = x - i, y - j, z - k
    f, g, h = f * f * (3 - 2 * f), g * g * (3 - 2 * g), h * h * (3 - 2 * h)
    i, j, k = int(i), int(j), int(k); s = 0.0
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                s += luck(i + a, j + b, k + c) * (f if a else 1 - f) * (g if b else 1 - g) * (h if c else 1 - h)
    return s
@njit(**fast)
def dab(x, y, z):
    """Which dab of paint a place belongs to: its middle and its own chance."""
    i, j, k = int(math.floor(x)), int(math.floor(y)), int(math.floor(z))
    best, bx, by, bz, chance = 9.0, x, y, z, 0.0
    for a in range(i - 1, i + 2):
        for b in range(j - 1, j + 2):
            for c in range(k - 1, k + 2):
                px, py, pz = a + luck(a, b, c), b + luck(b, c, a + 7), c + luck(c, a, b + 13)
                d = (x - px) ** 2 + (y - py) ** 2 + (z - pz) ** 2
                if d < best: best, bx, by, bz, chance = d, px, py, pz, luck(a + 3, b + 5, c + 9)
    return bx, by, bz, chance

# From distances to triangles

def sampler(f):
    """Distances on a grid, and the way out at single points, for one part."""
    @njit(parallel=True, fastmath=True)
    def grid(lo, n, h):
        out = np.empty((n[0], n[1], n[2]), np.float32)
        for i in prange(n[0]):
            for j in range(n[1]):
                for k in range(n[2]): out[i, j, k] = f(lo[0] + i * h, lo[1] + j * h, lo[2] + k * h)
        return out
    @njit(parallel=True, fastmath=True)
    def value(p):
        out = np.empty(len(p))
        for i in prange(len(p)): out[i] = f(p[i, 0], p[i, 1], p[i, 2])
        return out
    return grid, value

def slope(value, p, e):
    k = np.array([[1, -1, -1], [-1, -1, 1], [-1, 1, -1], [1, 1, 1.]])
    g = sum(value(p + q * e)[:, None] * q for q in k) / (4 * e)
    return g
def unit(v): return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)

def onto(value, p, e, steps=3, most=None):
    """Move points onto the skin."""
    for _ in range(steps):
        g = slope(value, p, e); l = (g ** 2).sum(1, keepdims=True)
        s = value(p)[:, None] * g / np.maximum(l, .05)
        if most: s *= np.minimum(1, most / np.maximum(np.linalg.norm(s, axis=1, keepdims=True), 1e-9))
        p = p - s
    return p

def mould(f, lo, hi, h, triangles, detail=None):
    """The triangles of a part: many at first, then only as many as its shape needs."""
    from skimage.measure import marching_cubes
    import fast_simplification as fs
    grid, value = sampler(f)
    lo, hi = np.array(lo, float), np.array(hi, float); n = np.ceil((hi - lo) / h).astype(int) + 1
    g = grid(lo, n, h)
    for s in (g[0], g[-1], g[:, 0], g[:, -1], g[:, :, 0], g[:, :, -1]):
        if s.min() < 0: print("   the box is too small", s.min())
    v, t, _, _ = marching_cubes(g, 0.0, spacing=(h, h, h)); v = v.astype(float) + lo; t = t[:, ::-1].astype(np.int32)
    v, t = crumbs(v, t)
    v = onto(value, v, h * .5, 1, h)
    if len(t) > triangles:
        v, t = fs.simplify(v.astype(np.float32), t, target_count=triangles, agg=3)
        # Some shapes stop it halfway: once more, and less careful.
        for agg in (5, 7, 9, 10):
            if len(t) > triangles * 1.1: v, t = fs.simplify(v.astype(np.float32), t, target_count=triangles, agg=agg, lossless=False)
        v = onto(value, v.astype(float), h * .5, 2, h * 2)
    # Outwards.
    a, b, c = (v[t[:, i]] for i in range(3))
    if np.einsum("ij,ij", np.cross(b - a, c - a), slope(value, (a + b + c) / 3, h)) < 0: t = t[:, ::-1]
    return v, t.astype(np.int64), value

def crumbs(v, t, least=.01):
    """Without loose bits that are far smaller than the rest."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    n = len(v); _, who = connected_components(coo_matrix((np.ones(len(t) * 2), (t[:, [0, 1]].ravel(), t[:, [1, 2]].ravel())), (n, n)), False)
    size = np.bincount(who[t[:, 0]]); keep = size[who[t[:, 0]]] >= least * size.max()
    t = t[keep]; used, t = np.unique(t, return_inverse=True)
    return v[used], t.reshape(-1, 3).astype(np.int32)

@njit(parallel=False, fastmath=True)
def _raster(uv, tri, size, which, bary):
    for t in range(len(tri)):
        ax, ay = uv[tri[t, 0]]; bx, by = uv[tri[t, 1]]; cx, cy = uv[tri[t, 2]]
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(area) < 1e-9: continue
        for y in range(max(int(min(ay, by, cy)) - 1, 0), min(int(max(ay, by, cy)) + 2, size)):
            for x in range(max(int(min(ax, bx, cx)) - 1, 0), min(int(max(ax, bx, cx)) + 2, size)):
                px, py = x + .5, y + .5
                b = ((px - ax) * (cy - ay) - (cx - ax) * (py - ay)) / area
                c = ((bx - ax) * (py - ay) - (px - ax) * (by - ay)) / area
                a = 1 - b - c
                # A little over the edge, so that no gap shows at seams.
                if min(a, b, c) > -.02:
                    if which[y, x] < 0 or min(a, b, c) >= 0:
                        which[y, x] = t; bary[y, x, 0] = a; bary[y, x, 1] = b; bary[y, x, 2] = c
def raster(uv, tri, size):
    which = np.full((size, size), -1, np.int32); bary = np.zeros((size, size, 3), np.float32)
    _raster(uv * size, tri, size, which, bary)
    return which, bary

def spread(img, have, rounds=12):
    """Lets the paint run a little past its edges, or seams would show from far away."""
    from scipy.ndimage import distance_transform_edt
    d, (y, x) = distance_transform_edt(~have, return_indices=True)
    return img[y, x]
