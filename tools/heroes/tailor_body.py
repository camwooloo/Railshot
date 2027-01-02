"""The tailor's body: a dressmaker's dummy of linen and turned wood in a coat it has not finished, over hoops that wait for a dress."""
from flesh import *
SX, SY, SZ = .186, 1.765, -.010; AX, AY = .5736, -.8192; UPPER, WRIST, HAND = .420, .800, 1.0
TORSO = np.array([[.95, .140, .118, -.004], [1.08, .160, .134, -.008], [1.18, .146, .120, -.006], [1.30, .096, .086, .000], [1.42, .122, .106, .006], [1.55, .162, .132, .010], [1.67, .178, .122, .000], [1.76, .150, .094, -.008], [1.82, .092, .070, -.008], [1.87, .052, .052, -.002], [1.93, .042, .042, .004]])
HOOPS = np.array([[.34, .415, .395, -.030], [.56, .375, .355, -.024], [.74, .335, .315, -.020], [.90, .286, .268, -.014], [1.05, .226, .210, -.010], [1.17, .158, .138, -.006], [1.30, .100, .090, .000], [1.42, .124, .108, .006], [1.55, .164, .134, .010], [1.67, .180, .124, .000], [1.76, .152, .096, -.008], [1.82, .094, .072, -.008], [1.87, .054, .054, -.002]])
LEG = ((.074, 1.130, -.004), (.084, .600, .012), (.092, .100, -.014), (.096, .024, .118))
@njit(**fast)
def trunk(x, y, z): return hull(TORSO, x, y, z)
@njit(**inl)
def arm_space(x, y):
    dx, dy = abs(x) - SX, y - SY; return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def sleeve(u, v, w): return smin(bone(u, v, w, .01, -.004, 0, UPPER, 0, -.002, .066, .048), bone(u, v, w, UPPER, 0, -.002, .72, 0, .0, .048, .040), .03)
@njit(**fast)
def under(x, y, z):
    u, v = arm_space(x, y); return smin(smax(trunk(x, y, z), y - 1.81, .04), smax(sleeve(u, v, z - SZ), y - 1.83, .04), .04)

@njit(**fast)
def form(x, y, z):
    """Linen stretched over a mould, sewn from long panels."""
    a = math.atan2(x, z); d = smax(trunk(x, y, z), .97 - y, .02); s = abs(x)
    for k in (0.0, .62, 1.57, 2.45): c = abs(abs(a) - k) * max(.05, math.sqrt(x * x + z * z)); d += .0022 * near(c, .0022) - .0010 * near(c - .0045, .0028)
    c = abs(y - 1.305); d += .0018 * near(c, .0022); return d
@njit(**inl)
def turned(t, l, r0, r1):
    """How thick a turned rod is along its length: beads and necks near both ends."""
    return mix(r0, r1, t / l) * (1 + .10 * math.sin(math.pi * clamp(t / l, 0, 1))) + .0045 * (near(t - .075, .010) + near(t - l + .075, .010)) - .0040 * (near(t - .095, .007) + near(t - l + .095, .007) + near(t - .055, .007))
@njit(**inl)
def rod(u, r, a, b, r0, r1): return max((r - turned(u - a, b - a, r0, r1)) * .92, max(a - u, u - b))
@njit(**fast)
def wood(x, y, z):
    """Arms, legs, neck: turned rods with a ball in every joint."""
    u, v = arm_space(x, y); w = z - SZ; r = math.sqrt(v * v + w * w); d = ball(u - .002, v, w, .0520) if x < 0 else 9.0
    d = min(d, min(rod(u, r, .03, UPPER - .015, .036, .030), rod(u, r, UPPER + .015, WRIST - .015, .034, .025))); d = min(d, smax(ball(u - UPPER, v, w, .0400), -abs(w) + .0035 if abs(u - UPPER) > .028 else -1.0, .002)); d = min(d, ball(u - WRIST, v, w, .0290))
    s = abs(x); k = (y - .600) / .530; hx, hz = mix(.084, .074, k), mix(.012, -.004, k); r = math.sqrt((s - hx) ** 2 + (z - hz) ** 2); d = min(d, rod(1.13 - y, r, .0, .505, .046, .038))
    k = (y - .100) / .500; hx, hz = mix(.092, .084, k), mix(-.014, .012, k); r = math.sqrt((s - hx) ** 2 + (z - hz) ** 2); d = min(d, rod(.600 - y, r, .025, .50, .040, .029)); d = min(d, ball(s - .084, y - .600, z - .012, .0500))
    r = math.sqrt(x * x + (z - .006) ** 2); d = min(d, max((r - .030 - .010 * near(y - 1.905, .010) - .006 * near(y - 1.935, .008)) * .9, abs(y - 1.91) - .065)); return d
@njit(**fast)
def hands(x, y, z):
    """Carved fingers, a joint in every one."""
    u, v = arm_space(x, y); U, V, W = .565 + (u - WRIST) / HAND, v / .66, (z - SZ) / .80; return hand(U, V, W, smax(math.sqrt(V * V + W * W) - .030, abs(U - .565) - .02, .01)) * .64

@njit(**inl)
def coat_way(a, y):
    t = clamp((1.20 - y) / .85, 0, 1.1); return .013 + .014 * step(0, .15, t) + (.004 + .034 * t) * (wave(a * 3.9 + .7 * math.sin(a * 2 + .4) + .5 * math.sin(t * 4)) - .5) + .004 * t * math.sin(a * 17 + t * 6)
@njit(**fast)
def coat(x, y, z):
    """Cut for somebody grand. The left sleeve is on, the right one is still only pinned."""
    a = math.atan2(x, z + .006); b = abs(a); o = hull(HOOPS, x, y, z) - coat_way(a, y); u, v = arm_space(x, y); w = z - SZ; c = math.atan2(w, v); t = abs(o) - .0052
    edge = .10 + .18 * step(1.38, 1.66, y) + 2.05 * step(1.24, .95, y) ** .7 + .22 * step(.95, .4, y); hem = .400 + .012 * math.sin(a * 6 + 1) + .05 * (1 - abs(abs(b - 2.62)) / .5 if abs(b - 2.62) < .5 else 0) * -1 + .16 * near(b - 3.14159, .13)
    t = smax(t, (edge - b) * .16, .005); t = smax(t, hem - y, .004); t = smax(t, y - 1.805, .015); t = smax(t, -max(abs(x) - .002 - .14 * max(1.10 - y, 0), max(y - 1.10, z)), .005); t -= .0035 * near((edge - b) * .16 + .006, .004)
    if x > 0:
        m = sleeve(u, v, w) - .009; m -= .0060 * (wave(u * 44 + 1.1 * math.sin(c + .7)) - .45) * near(u - UPPER, .07) + .0110 * (wave(c * 5 + .7) - .35) * near(u - .035, .045); m = smax(m, u - .690, .006); r = math.sqrt(v * v + w * w); k = .0560 + .014 * step(.60, .69, u); m = smin(m, smax(abs(r - k) - .0052, max(.600 - u, u - .695), .004), .004); m = smax(m, -max(r - k + .010, .64 - u), .003); t = smin(t, m, .020)
    else: t = smax(t, -(math.sqrt(((y - 1.745) / 1.35) ** 2 + (z - SZ) ** 2) - .070 if x < -.120 else 1.0), .005); t = smin(t, math.sqrt((math.sqrt(((y - 1.745) / 1.30) ** 2 + (z - SZ) ** 2) - .070) ** 2 + max(abs(o) - .003, 0) ** 2) - .0068 if x < -.10 else 9.0, .003)
    # Peaked lapels and a collar like a blade.
    q = (b - edge) * .16; tip = near(y - 1.655, .030); l = smax(abs(o - .0095 - .004 * step(.01, .04, q)) - .0045, max(-q - .002, max(q - .014 - .058 * step(1.36, 1.64, y) * step(1.79, 1.66, y) - .026 * tip, max(1.34 - y, y - 1.785))), .003); d = smin(t, max(l, -z), .002)
    r = math.sqrt((x / 1.02) ** 2 + (z + .004) ** 2); k = clamp((y - 1.77) / .17, 0, 1); way = .074 + .040 * k ** 1.5; h = 1.955 - .13 * step(.1, 1.0, math.cos(a)) + .006 * math.sin(a * 5); q = smax(abs(r - way) - .0052, max(1.765 - y, y - h), .004); return smin(d, smax(q, -max(b - .42 - .3 * k, -z), .006), .010)
@njit(**fast)
def ribbons(x, y, z):
    """Tapes that hold the hoops, and a sash."""
    a = math.atan2(x, z + .010); o = hull(HOOPS, x, y, z) - .003; k = a * 8 / (2 * math.pi) + .5; f = abs(k - math.floor(k) - .5) * 2 * math.pi / 8 * max(.1, math.sqrt(x * x + z * z)); d = smax(abs(o) - .0028, max(f - .0120, max(.545 - y, y - 1.22)), .002)
    return min(d, smax(abs(hull(TORSO, x, y, z) - .012 + .003 * math.sin(y * 260 + a * 2)) - .0065, abs(y - 1.245 - .010 * math.sin(a + .6)) - .042, .004))
TAPE = ((.082, 1.800, .060), (.100, 1.640, .150), (.094, 1.450, .140), (.110, 1.260, .125), (.120, 1.060, .175))
@njit(**fast)
def tape(x, y, z):
    """The measure around its neck."""
    d = 9.0; a = math.atan2(x, z); r = math.sqrt(x * x + z * z); s = abs(x); end = 1.02 if x > 0 else 1.34
    for i in range(4):
        p, q = TAPE[i], TAPE[i + 1]; t = clamp((p[1] - y) / (p[1] - q[1]), 0, 1); cx, cz = mix(p[0], q[0], t), mix(p[2], q[2], t); cz = max(cz, .0); bx, bz = s - cx, z - ahead(HOOPS, cx, clamp(y, .9, 1.80)) - .040; bx, bz = spin(bx, bz, -.35); d = min(d, smax(abs(bz) * .9 - .0024, max(abs(bx) - .0135, max(y - p[1], max(q[1] - y, end - y))), .002))
    return min(d, smax(abs(math.sqrt((x / 1.02) ** 2 + (z + .004) ** 2) - .104 + .2 * max(1.80 - y, 0)) - .0026, max(abs(y - 1.815 - .15 * min(z, 0) * 0) - .0140, z - .045), .002))
@njit(**fast)
def cushion(x, y, z):
    """A pincushion on the left wrist."""
    u, v = arm_space(x, y); w = z - SZ
    if x < 0: return 1.0
    b = math.atan2(w, u - .745); q = egg(u - .745, v - .046, w, .037, .026, .037) - .0030 * (wave(b * 3) - .6); return q
@njit(**fast)
def boots(x, y, z):
    """Narrow and buttoned, with a heel nobody alive could stand on."""
    s = abs(x) - .096; fx = s - .03 * max(z, 0); up = .050 * step(.07, -.02, z); yy = y - up; r0 = bone(s, y, z, -.004, .330, -.002, -.003, .13, -.014, .0490, .0360); leg = smax(r0, y - .300 - .020 * math.cos(math.atan2(s, z)), .004)
    t = egg(fx, yy - .036 + .12 * max(z - .03, 0), z - .050, .0370, .036, .112); t = smin(t, bone(fx, yy, z, 0, .030, .10, 0, .016, .205, .022, .0060), .025); t = smin(t, egg(fx, y - .095, z + .020, .0340, .050, .042), .03); d = smin(leg, t, .028); d = smax(d, .010 - yy, .004)
    so = smax(egg(fx, 0, z - .070, .0360, 1, .132), abs(yy - .008) - .0055, .003); d = smin(d, max(so, -.055 - z), .002); d = smin(d, bone(fx, y, z, 0, .060, -.038, 0, .006, -.030, .0230, .0130), .006); d = smax(d, -y, .002)
    for i in range(6): h = .120 + .032 * i; a = .95; rr = .0385 + .0125 * step(.13, .33, h); d = min(d, egg(s - rr * math.sin(a) * (1 if x > 0 else -1) * (1 if x > 0 else -1), y - h, z + .012 - rr * math.cos(a), .0060, .0060, .0050))
    return d
@njit(**fast)
def straps(x, y, z):
    """The harness of the rack, a belt with a roll of tools."""
    o = hull(HOOPS, x, y, z); s = abs(x); cx = .088; q = under(x, y, z); k = smax(abs(q - .0235) - .0042, abs(s - cx) - .0115, .003); d = smax(k, max(1.20 - y, z - .03), .003); k2 = smax(abs(o - .0285) - .0040, abs(s - .075 - .02 * step(1.5, 1.7, y)) - .0115, .003); d = min(d, smax(k2, max(1.165 - y, .03 - z), .003))
    l = smax(abs(o - .030) - .0045, abs(y - 1.165 + .05 * math.sin(math.atan2(x, z) + .5)) - .0150, .003); d = min(d, l); a = math.atan2(x, z); return min(d, smax(abs(o - .0385) - .0070 - .0025 * math.cos(a * 42), max(abs(a - 1.15) * .17 - .060, abs(y - 1.115) - .044), .004))
@njit(**fast)
def iron(x, y, z):
    """Shears on the belt."""
    px, py, pz = x + .190, y - 1.120, z - .060; px, pz = spin(px, pz, .9); px, py = spin(px, py, .10); d = 9.0
    for s in (-1, 1): qx, qy = spin(px, py + .085, .10 * s); d = min(d, smax(max(abs(pz - .0035 * s) - .0028, abs(qx - .006 * s) - .0155 * clamp((qy + .225) / .15, 0, 1)), max(qy, -.225 - qy), .002)); d = min(d, smax(math.sqrt((math.sqrt(((qx - .030 * s) / .82) ** 2 + ((qy - .060) / 1.35) ** 2) - .026) ** 2 + (pz - .0035 * s) ** 2) - .0062, -1., .001)); d = min(d, bone(qx, qy, pz - .0035 * s, .006 * s, -.01, 0, .012 * s, .032, 0, .0085, .0070))
    return min(d, egg(px, py + .085, pz, .010, .010, .0095))
@njit(**fast)
def brass(x, y, z):
    """Hoops, buttons, rings at the neck and wrists, pins that hold the missing sleeve."""
    o = hull(HOOPS, x, y, z); d = 9.0; a = math.atan2(x, z + .010)
    for h in (1.06, .90, .73, .55): d = min(d, math.sqrt(max(abs(o) - .0015, 0) ** 2 + (y - h - .012 * math.sin(a * 2 + h * 9)) ** 2) - .0050)
    u, v = arm_space(x, y); w = z - SZ; r = math.sqrt(v * v + w * w); d = min(d, math.sqrt((r - .027) ** 2 + (u - .775) ** 2) - .0050); d = min(d, math.sqrt((math.sqrt(x * x + (z - .002) ** 2) - .046) ** 2 + (y - 1.868) ** 2) - .0070)
    if z > 0:
        for i in range(4): h = 1.275 + .055 * i; zz = ahead(HOOPS, .030, h) + .016; d = min(d, egg(x - .030, y - h, z - zz, .0095, .0095, .0060))
    if x < 0:
        for i in range(7): t = i * .8976; cy, cz = 1.745 + .091 * math.sin(t), SZ + .070 * math.cos(t); d = min(d, bone(x, y, z, -.155, cy, cz, -.205, cy + .018 * math.sin(t), cz + .022 * math.cos(t), .0017, .0017)); d = min(d, ball(x + .207, y - cy - .018 * math.sin(t), z - cz - .022 * math.cos(t), .0058))
    else:
        for i in range(6): t = i * 1.047 + .3; k = .015 + .006 * (i % 2); d = min(d, bone(u, v, w, .745 + k * math.cos(t), .060, k * math.sin(t), .745 + 1.9 * k * math.cos(t), .108, 1.9 * k * math.sin(t), .0014, .0014)); d = min(d, ball(u - .745 - 1.9 * k * math.cos(t), v - .109, w - 1.9 * k * math.sin(t), .0052))
    zz = ahead(HOOPS, .0, 1.165) + .034; d = min(d, max(brick(x, y - 1.140, z - zz, .022, .022, .0045, .004), -brick(x, y - 1.140, z - zz, .0145, .0145, .03, .003))); return d

# What it carries

RZ = -.190
@njit(**inl)
def bolt_space(i, x, y, z):
    """Three bolts of cloth that stand fanned out."""
    px, py, pz = x - (i - 1) * .088, y - 1.33, z - RZ + (.030 if i == 1 else 0.0); px, py = spin(px, py, (i - 1) * .17); py, pz = spin(py, pz, -.06); return px, py, pz
@njit(**fast)
def bolts(x, y, z):
    d = 9.0
    for i in range(3):
        px, py, pz = bolt_space(i, x, y, z); r = math.sqrt(px * px + pz * pz); a = math.atan2(px, pz); R = (.056, .062, .050)[i] + .0035 * (a / 6.283); L = (.300, .350, .265)[i]; spiral = .0028 * math.sin(r * 780 - a); e = max(r - R - .0016 * math.sin(a * 5 + py * 9), abs(py - L + .30) - L - spiral - .004 * math.sin(a * 2 + i)); d = min(d, e * .9)
    # A length that has come loose.
    px, py, pz = bolt_space(2, x, y, z); t = clamp((1.50 - y) / .62, 0, 1); cx = .150 + .030 * t; w = .100 - .03 * t; cz = RZ - .058 - .030 * t - .020 * math.sin((x - cx) * 42 + 2 * t) - .012 * math.sin(y * 13); d = smin(d, smax(abs(z - cz) * .75 - .0036, max(abs(x - cx) - w, max(.900 + .012 * math.sin(x * 90) - y, y - 1.52)), .003), .008); return d
@njit(**fast)
def rack(x, y, z):
    """Leather around the bolts, a wooden square, the core of a great spool."""
    d = 9.0; q = 9.0
    for i in range(3): px, py, pz = bolt_space(i, x, y, z); r = math.sqrt(px * px + pz * pz); q = smin(q, r - (.056, .062, .050)[i], .03)
    for h in (1.22, 1.50): d = min(d, smax(abs(q - .0065) - .0040, abs(y - h - .15 * x * 0) - .0165, .003))
    d = min(d, smax(q - .010, abs(y - 1.055) - .030, .008)); return d
@njit(**fast)
def square(x, y, z):
    """A tailor's square as long as a leg."""
    px, py, pz = x + .050, y - 1.52, z - RZ - .062; px, py = spin(px, py, .30); d = brick(px, py, pz, .0165, .470, .0042, .002); d = min(d, brick(px - .115, py - .455, pz, .130, .0165, .0042, .002)); sx, sy, sz = x - .0, y - 1.100, z - RZ + .135; r = math.sqrt(sy * sy + sz * sz)
    return min(d, min(max(r - .070, abs(abs(sx) - .085) - .0085), max(r - .022, abs(sx) - .10)))
@njit(**fast)
def thread(x, y, z):
    """Thread that shines in the dark: on the spool, and one end that it always has in hand."""
    sx, sy, sz = x, y - 1.100, z - RZ + .135; r = math.sqrt(sy * sy + sz * sz); d = max(r - .056 + .006 * (sx / .075) ** 2 - .0022 * abs(math.sin(sx * 480 + .5 * math.atan2(sy, sz))), abs(sx) - .076); return max(d, .015 - r)
LT = ((.010, 1.055, -.370), (.030, .900, -.440), (.010, .740, -.440), (.035, .580, -.450))
@njit(**fast)
def loose(x, y, z): d = 9.0; return min(min(stick(x, y, z, LT[0], LT[1], .0036, .0034), stick(x, y, z, LT[1], LT[2], .0034, .0032)), stick(x, y, z, LT[2], LT[3], .0032, .0022))
