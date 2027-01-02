"""The kite flyer's head: young, wide awake, hair that no wind has ever left alone, and a hat folded from a sheet of paper."""
from flesh import *
HX, HY, HZ = 0., 1.598, .026; BIG = .965
M = measures(WIDE=.077, TALL=.101, DEEP=.103, JAW=.053, CORNER=.045, CORNER_Y=-.054, CHIN_Y=-.103, CHIN=.0145, CHIN_Z=.064, CHEEK_X=.046, CHEEK=.019, BROW=.0040, BROW_Y=.0300, EYE_X=.0330, EYE_R=.0208, OPEN=.0088, TILT=.16, TIP_Y=-.029, TIP_Z=.1015, BUMP=-.0008, NOSE=.0084, MOUTH_Y=-.0655, MOUTH=.0270, LIP=.0082, EAR=.98, AGE=.04, HOLLOW=.16)
@njit(**inl)
def at(x, y, z): return (x - HX) / BIG, (y - HY) / BIG, (z - HZ) / BIG
@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = at(wx, wy, wz); d = face(M, abs(x), y - 3.6 * x * x * near(y + .0655, .022) * step(.04, .07, z), z); return smin(d * BIG, smin(bone(wx, wy, wz, 0, 1.44, -.010, 0, HY - .055, HZ - .024, .052, .050), bone(abs(wx), wy, wz, .012, 1.45, .030, .046, HY - .055, HZ - .022, .0095, .010), .02), .022)
@njit(**fast)
def eyes(wx, wy, wz): x, y, z = at(wx, wy, wz); return min(eyeball(M, abs(x), y, z), brows(M, abs(x), y, z, .0062, .006, .92)) * BIG
def locks():
    """Every lock starts at the skull, and all of them lie in one wind, from the front left."""
    o = []; rng = np.random.default_rng(5)
    def add(a, e, l, r, up=0., side_=0.):
        n = np.array([math.sin(a) * math.cos(e), math.sin(e), math.cos(a) * math.cos(e)]); p = np.array([0, .036, -.018]) + n * np.array([.072, .088, .094]); wind = np.array([-.42 + side_, .26 + up, -.86]); wind /= np.linalg.norm(wind); d = n * .75 + wind * .55; d /= np.linalg.norm(d); q = p + d * l * .42; f = wind + n * .18 + np.array([0, .10, 0]); f /= np.linalg.norm(f); s = q + f * l * .36; g = wind + np.array([0, .36, .10]); g /= np.linalg.norm(g); o.append(np.concatenate([p, q, s, s + g * l * .30, [r]]))
    for i, a in enumerate(np.linspace(-2.9, 2.9, 11)): add(a, .18 + .10 * (i % 2), .115 + .03 * (i % 3) + .02 * abs(a) / 2.9, .027, -.35)
    for i, a in enumerate(np.linspace(-2.7, 2.7, 10)): add(a, .62 + .08 * (i % 2), .150 + .03 * (i % 2), .030, .05)
    for i, a in enumerate(np.linspace(-2.2, 2.6, 7)): add(a, 1.06, .165 + .035 * (i % 2), .031, .25)
    for i, a in enumerate(np.linspace(1.35, 4.95, 10)): add(a, -.02 + .05 * (i % 2), .135 + .035 * (i % 3), .027, -.15)
    for a in (-2.6, -3.1, 2.7): add(a, -.30, .10, .024, -.9)
    # Two that fall into the forehead.
    o.append([.018, .112, .072, .046, .104, .104, .062, .070, .112, .060, .038, .106, .017]); o.append([-.012, .114, .074, -.030, .108, .108, -.058, .084, .104, -.078, .062, .086, .018]); o.append([.058, .088, .052, .084, .078, .062, .092, .042, .056, .088, .006, .050, .014]); return np.array(o)
LOCKS = locks()
@njit(**fast)
def hair(wx, wy, wz):
    x, y, z = at(wx, wy, wz); s = abs(x); k = egg(x, y - .040, z + .018, .0845, .1030, .1080); line_ = y - .062 + .020 * math.cos(x * 30) * 0 - .55 * max(.05 - z, 0) * 0; front = max(.072 - y - .5 * max(s - .04, 0), .030 - z) if z > .03 else max(.0 - y - .2, -1.)
    d = smax(k - .0018 * math.sin(x * 260 + z * 120), min(max(z - .030 - .6 * max(y - .060, 0), .0) + 0.0, .2) if y < .075 else -1., .006); d = smax(d, -.050 - y + .30 * max(z + .02, 0), .012); best = 9.0
    for i in range(len(LOCKS)):
        L = LOCKS[i]; r = L[12]; e = 9.0; T = 0.0; fx = 0.0
        if (x - L[3]) ** 2 + (y - L[4]) ** 2 + (z - L[5]) ** 2 > .035: continue
        for j in range(3):
            ax, ay, az, bx, by, bz = L[j * 3], L[j * 3 + 1], L[j * 3 + 2], L[j * 3 + 3], L[j * 3 + 4], L[j * 3 + 5]; dx, dy, dz = bx - ax, by - ay, bz - az; px, py, pz = x - ax, y - ay, z - az; t = clamp((px * dx + py * dy + pz * dz) / (dx * dx + dy * dy + dz * dz), 0, 1); q = math.sqrt((px - dx * t) ** 2 + (py - dy * t) ** 2 + (pz - dz * t) ** 2); g = (j + t) / 3; h = q - r * (1.02 - .98 * g ** 1.35)
            if h < e: e = h; T = g; fx = (px - dx * t) * 1.0 + (py - dy * t) * .7 - (pz - dz * t) * .4
        e += .0022 * (wave(fx * 210 + i) - .5) * 2 * (1 - T); best = smin(best, e * .9, .004)
    X, Y, Z = hat_space(wx, wy, wz); best = smax(best, min(Y - .002, k - .010), .008)
    return smin(d, best, .006) * BIG
@njit(**inl)
def hat_space(wx, wy, wz):
    x, y, z = at(wx, wy, wz); y -= .106; z += .016; y, z = spin(y, z, -.16); x, y = spin(x, y, .17); return x, y, z
@njit(**fast)
def hat(wx, wy, wz):
    """One sheet: two sides that meet in a ridge, and a brim turned up twice."""
    x, y, z = hat_space(wx, wy, wz); s = abs(x); h = .162; k = clamp(y / h, 0, .97); q = ((s / .156) ** 1.5 + (abs(z) / .112) ** 1.5) ** (1 / 1.5); d = smax(abs((q - (1 - k)) * .100) * .80 - .0032, max(y - h, -.004 - y), .002)
    q = math.sqrt((x / (.168 + .10 * max(y, 0))) ** 2 + (z / (.120 + .10 * max(y, 0))) ** 2); o = (q - 1) * (.168 * .120) / math.sqrt((.120 * x / .168 / max(q, .1)) ** 2 + (.168 * z / .120 / max(q, .1)) ** 2 + 1e-6); top = .046 + .40 * max(s - .05, 0); d = min(d, smax(abs(o) * .9 - .0038, max(y - top, -.006 - y), .002))
    return (d + .0016 * near(x, .0016) * (z > 0) + .0014 * near(s - .075 - .3 * y, .0015)) * BIG
@njit(**inl)
def wheel_space(wx, wy, wz):
    x, y, z = hat_space(wx, wy, wz); x, y, z = x - .112, y - .128, z - .100; x, z = spin(x, z, -.42); y, z = spin(y, z, .18); return x, y, z
@njit(**fast)
def wheel(wx, wy, wz):
    """A pinwheel of four folded corners."""
    x, y, z = wheel_space(wx, wy, wz); d = 9.0
    for i in range(4):
        a = i * math.pi / 2 + .35; u, v = x * math.cos(a) + y * math.sin(a), -x * math.sin(a) + y * math.cos(a); t = clamp(v / .050, 0, 1); curl = .026 * math.sin(math.pi * clamp(u / .060, 0, 1)) * (1 - t) + .002; e = max(-v, max(u - .066 + .25 * v, (v - u * .98) * .71)); d = min(d, smax(abs(z - curl) * .70 - .0020, max(e, -u), .001)); d = min(d, smax(abs(z - curl * .15) * .8 - .0018, max(max(-v, v - .8 * u), u - .060), .001))
    return d * BIG
@njit(**fast)
def pin(wx, wy, wz):
    x, y, z = wheel_space(wx, wy, wz); d = ball(x, y, z - .010, .0078); d = min(d, bone(x, y, z, 0, 0, .008, 0, 0, -.018, .0024, .0024)); X, Y, Z = hat_space(wx, wy, wz); d = min(d, bone(X, Y, Z, .088, .010, .088, .116, .128, .084, .0034, .0030)); ex, ey, ez = at(wx, wy, wz)
    return min(d, math.sqrt((math.sqrt((ey + .047) ** 2 + (ez + .008) ** 2) - .0125) ** 2 + (abs(ex) - M[WIDE] - .006) ** 2) - .0022) * BIG
