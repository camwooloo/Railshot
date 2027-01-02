"""The bellfounder's head: small on those shoulders, broad in the jaw, a braid as thick as a rope, and a founder's shield pushed up over a leather cap."""
from flesh import *
HX, HY, HZ = 0., 1.842, .080; BIG = 1.06
M = measures(WIDE=.083, TALL=.100, JAW=.069, CORNER=.060, CORNER_Y=-.060, CHIN_Y=-.108, CHIN=.0225, CHIN_Z=.066, CHEEK_X=.050, CHEEK=.0225, BROW=.0100, BROW_Y=.0265, EYE_X=.0335, EYE_R=.0190, OPEN=.0058, TILT=.06, TIP_Y=-.030, TIP_Z=.1035, BUMP=.0035, NOSE=.0125, MOUTH_Y=-.0685, MOUTH=.0300, LIP=.0080, EAR=.95, AGE=.36, HOLLOW=.1)
@njit(**inl)
def at(x, y, z): return (x - HX) / BIG, (y - HY) / BIG, (z - HZ) / BIG
@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = at(wx, wy, wz); d = face(M, abs(x), y, z)
    # A scar from a splash of bronze, down her right cheek.
    k = abs(x + .052 + .006 * math.sin(y * 90)) - .0035; d += .0014 * step(.004, -.001, k) * step(-.060, -.045, y) * step(.020, .005, y) * step(.0, .03, z); d -= .0008 * near(k - .003, .002) * step(-.060, -.045, y) * step(.020, .005, y) * step(.0, .03, z)
    return smin(d * BIG, smin(bone(wx, wy, wz, 0, 1.60, -.010, 0, HY - .055, HZ - .030, .104, .074), bone(abs(wx), wy, wz, .028, 1.64, .060, .060, HY - .055, HZ - .024, .016, .016), .03), .030)
@njit(**fast)
def eyes(wx, wy, wz): x, y, z = at(wx, wy, wz); return min(eyeball(M, abs(x), y, z), brows(M, abs(x), y, z, .0070, .002)) * BIG
ROPE = ((.062, 1.800, -.050), (.128, 1.735, -.010), (.190, 1.650, .105), (.176, 1.520, .218), (.160, 1.400, .262), (.150, 1.270, .292))
@njit(**fast)
def rope(wx, wy, wz):
    """Three strands that wind around each other along a way of points."""
    best = 9.0
    for i in range(5):
        a, b = ROPE[i], ROPE[i + 1]; dx, dy, dz = b[0] - a[0], b[1] - a[1], b[2] - a[2]; l = math.sqrt(dx * dx + dy * dy + dz * dz); dx, dy, dz = dx / l, dy / l, dz / l; px, py, pz = wx - a[0], wy - a[1], wz - a[2]; T = px * dx + py * dy + pz * dz; t = clamp(T, 0, l); px, py, pz = px - dx * T, py - dy * T, pz - dz * T
        g = i * .125 + t; R = .034 - .010 * step(.25, .62, g); m = math.sqrt(dy * dy + dx * dx) + 1e-6; f = (px * -dy + py * dx) / m; n = pz * m - dz * (px * dx + py * dy) / m
        for k in range(3): w = g * 46 + k * 2.0944; d = math.sqrt((f - R * .62 * math.sin(w)) ** 2 + (n - R * .30 * math.sin(2 * w)) ** 2 + (T - t) ** 2) - R * .62 - .0011 * math.sin(f * 900 + n * 500 + g * 130); best = min(best, d * .8)
    return best
@njit(**fast)
def hair(wx, wy, wz):
    X, y, z = at(wx, wy, wz); x = abs(X); a = math.atan2(x, y - .01); d = egg(x, y - .041, z + .020, .0875, .1080, .1110)
    # Shaved at the sides, and above it thick ropes of hair that run back.
    top = step(.066, .052, x + .25 * max(.02 - y, 0)); g = wave(X * 105 + 1.2 * math.sin(z * 24)); k = y - .086 - .006 * math.cos(x * 70) + .9 * max(x - .050, 0); edge = max(k * 1.0, .016 - z + .30 * min(y, 0)); d -= top * (.016 * step(.0, .055, edge) + .0065 * g + .0016 * math.sin(X * 700 + z * 60)); d += .0075 * step(.018, .0, edge); d = smax(d, -edge, .003)
    d = smax(d, -.070 - y + .30 * max(z + .02, 0), .012); d = smin(d, egg(X - .030, y + .030, z + .100, .058, .050, .036) - .004 * wave(X * 90 + y * 60), .02)
    return min(d * BIG, rope(wx, wy, wz))
@njit(**fast)
def rings(wx, wy, wz):
    """Brass around the braid, a small bell at its end."""
    d = 9.0
    for a, b, t, r in ((3, 4, .1, .036), (4, 5, .55, .034), (4, 5, .95, .032)):
        p, q = ROPE[a], ROPE[b]; dx, dy, dz = q[0] - p[0], q[1] - p[1], q[2] - p[2]; l = math.sqrt(dx * dx + dy * dy + dz * dz); px, py, pz = wx - p[0] - dx * t, wy - p[1] - dy * t, wz - p[2] - dz * t; k = (px * dx + py * dy + pz * dz) / l; m = math.sqrt(max(px * px + py * py + pz * pz - k * k, 0)); d = min(d, smax(abs(m - r) - .0045, abs(k) - .0100, .003))
    px, py, pz = wx - .147, wy - 1.222, wz - .298; r = math.sqrt(px * px + pz * pz); k = .012 + .016 * step(.030, -.022, py); d = min(d, smax(abs(r - k) * .85 - .003, abs(py) - .026, .003)); d = min(d, smin(can(px, py - .026, pz, .013, .004, .003), ball(px, py + .026, pz, .0085), .001)); x, y, z = at(wx, wy, wz); ex = abs(x) - M[WIDE] - .008
    return min(d, math.sqrt((math.sqrt((y + .046) ** 2 + (z + .008) ** 2) - .0105) ** 2 + ex * ex) * BIG - .0026)
@njit(**fast)
def cap(wx, wy, wz):
    """Hide sewn from four pieces, with a flap over the neck."""
    X, y, z = at(wx, wy, wz); x = abs(X); d = egg(x, y - .046, z + .020, .1090, .1350, .1375); a = math.atan2(X, z + .02); s = abs(math.sin(a * 2 + .78)); d += .0030 * math.exp(-s * 16) - .0022 * math.exp(-abs(s - .12) * 30); d -= .0030 * (wave(a * 7 + y * 50) - .5) * near(y - .03, .03)
    lo = .048 - .035 * step(.05, -.03, z) - .085 * step(-.02, -.09, z); d = smax(d, lo - y, .006); r = math.sqrt(x * x + ((z + .018) * .84) ** 2); flap = smax(abs(r - .112 - .25 * max(.01 - y, 0)) - .0055, max(-.095 - y, max(y - .05, z + .015)), .005); d = smin(d, flap, .008)
    d = smin(d, smax(abs(egg(x, 0, z + .020, .113, 1, .139)) - .0055, abs(y - lo - .010 - .0) - .0125, .004), .003); return smax(d, -egg(x, y - .040, z + .020, .1020, .127, .128), .004) * BIG
@njit(**inl)
def shield_space(X, y, z):
    y, z = y - .040, z + .005; y, z = spin(y, z, -1.22); return X, y, z
@njit(**fast)
def shield(wx, wy, wz):
    """The shield against sparks, pushed up, with its dark window."""
    X, y, z = at(wx, wy, wz); px, py, pz = shield_space(X, y, z); x = abs(px); o = egg(x, py + .035, pz + .005, .125, .190, .150); e = max(max(-.170 - py + 1.4 * max(x - .05, 0) ** 1.15, py - .030), .030 - pz); d = smax(abs(o) - .0042, e, .004); d = smin(d, smax(abs(o) - .0072, abs(e + .006) - .0065, .003), .003)
    w = max(abs(py + .055) - .026, x - .066); d = smin(d, smax(abs(o - .003) - .0085, abs(w - .004) - .0065, .003), .002); d = smax(d, -max(w, .002 - o), .002)
    for i in range(5): d = smax(d, -max(max(abs(py + .125) - .010, abs(x - i * .012) - .0028), .05 - pz), .002) if i < 4 else d
    # Arms that hold it at the temples, and their pins.
    d = min(d, smax(abs(x - .117) - .0036, max(bone(0, py, pz, 0, -.02, .035, 0, .0, -.004, .018, .016), -.1), .002)); q = math.sqrt(py * py + (pz + .004) ** 2); return min(d, smin(smax(q - .0165, abs(x - .1225) - .0045, .003), smax(q - .008, abs(x - .128) - .004, .002), .002)) * BIG
