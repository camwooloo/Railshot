"""The beekeeper's body: a quilted jacket, a long split skirt, laced boots, gauntlets, and a straw hive carried on the back."""
from clay import *
from clay import fast, inl
from lamplighter_body import hand
SX, SY, SZ = .182, 1.445, -.018        # shoulder joint
AX, AY = .5736, -.8192                 # the way the arm hangs at rest
UPPER, WRIST = .275, .530              # from the shoulder to the elbow and to the hand

#  height: half width, half depth, middle
TORSO = np.array([[.80, .178, .136, -.016], [.90, .184, .142, -.016], [.98, .176, .134, -.012], [1.06, .152, .112, -.006], [1.13, .132, .099, -.002], [1.20, .136, .104, .002], [1.29, .158, .124, .008],
                  [1.36, .168, .124, .006], [1.43, .158, .104, -.008], [1.48, .104, .078, -.018], [1.52, .068, .064, -.018], [1.56, .058, .058, -.014]])

@njit(**fast)
def trunk(x, y, z):
    w, d, c = table(TORSO, 1, y), table(TORSO, 2, y), table(TORSO, 3, y)
    q = math.sqrt((x / w) ** 2 + ((z - c) / d) ** 2)
    return (q - 1) * (w * d) / math.sqrt((w * (z - c) / max(q, 1e-4) / d) ** 2 + (d * x / max(q, 1e-4) / w) ** 2 + 1e-9) * .96 if q > .2 else -min(w, d) * .8
@njit(**fast)
def front(x, y):
    """Where the front of the body is at this place."""
    w, d, c = table(TORSO, 1, y), table(TORSO, 2, y), table(TORSO, 3, y); return c + d * math.sqrt(max(1 - (x / w) ** 2, .05))
@njit(**inl)
def arm_space(x, y):
    dx, dy = abs(x) - SX, y - SY
    return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def sleeve(x, y, z):
    """Full at the shoulder and narrow below."""
    u, v = arm_space(x, y); w = z - SZ
    b = bone(u, v, w, .050, -.006, 0, UPPER, 0, -.004, .074, .051)
    return smin(b, bone(u, v, w, UPPER, 0, -.004, .47, 0, .004, .051, .043), .03)
@njit(**fast)
def under(x, y, z):
    return smin(smax(trunk(x, y, z), y - 1.495, .05), smax(sleeve(x, y, z), y - 1.505, .06), .055)

@njit(**inl)
def comb(a, b):
    """Distance to the walls of a honeycomb with cells one wide."""
    k = 1.7320508
    p, q = a - math.floor(a + .5), b - k * math.floor(b / k + .5); r, s = a + .5 - math.floor(a + 1.0), b + k / 2 - k * math.floor(b / k + 1.0)
    if r * r + s * s < p * p + q * q: p, q = r, s
    p, q = abs(p), abs(q)
    return .5 - max(p, p * .5 + q * k / 2)

@njit(**fast)
def jacket(x, y, z):
    """Quilted in cells like a comb, closed on her right, with a short flared skirt below the waist and a high collar."""
    side = 1.0 if x > 0 else -1.0; a = math.atan2(x, z + .008)
    low = step(1.10, .94, y) * step(.85, .30, abs(a)) * step(-.02, .02, z)
    t = trunk(x, y, z) - .010 - low * (.022 + .016 * (wave(a * 5 + .5) - .5))
    plain = step(1.085, 1.105, y) * step(1.455, 1.435, y)
    lapx = x + .070 - .05 * max(y - 1.2, 0)
    cell = comb(a * 3.6, y * 23.0 * 1.0)
    t -= .0085 * (1 - math.exp(-max(cell, 0) * 7)) * plain * step(.012, .022, abs(lapx) if z > 0 else 1.0)
    # The right side over the left, with a corded edge.
    t -= .0060 * step(-.002, .002, lapx) * step(.0, .03, z) * step(.16, .12, x)
    t -= .0045 * near(lapx - .004, .0040) * step(.0, .03, z)
    hem = .945 + .075 * step(.45, .9, abs(a)) + .014 * math.cos(a * 2) + .010 * math.sin(a * 5)
    gap = (abs(x + .075) - .004 - .24 * max(1.055 - y, 0.0)) if z > 0 else (abs(x) - .004 - .20 * max(1.03 - y, 0.0))
    t = smax(t, -max(gap, y - 1.055), .010)
    t = smax(t, hem - y, .006)
    hollow = trunk(x, y, z) - .002 - low * (.022 + .016 * (wave(a * 5 + .5) - .5))
    t = smax(t, -max(hollow, y - 1.05), .004)
    t = smax(t, y - 1.500, .008)
    u, v = arm_space(x, y); w = z - SZ; b = math.atan2(w, v); s = sleeve(x, y, z)
    # Gathered at the shoulder, and again above the elbow where a band holds the fullness.
    s -= .008 * (wave(b * 6 + .7) - .45) * near(u - .020, .055)
    s -= .0060 * (wave(b * 7 + 2) - .45) * near(u - .175, .040)
    s = smin(s, smax(abs(math.sqrt(v * v + (w + .003) ** 2) - .0630) - .0060, abs(u - .208) - .0095, .005), .003)
    s -= .0070 * (wave(u * 60 + 1.1 * math.sin(b + side * .6)) - .45) * near(u - UPPER, .045)
    s -= .0030 * (wave(u * 42 + 2.2 * math.sin(b)) - .5) * near(u - .11, .05)
    s = smax(s, u - .47, .01)
    d = smin(t, s, .022)
    # Collar: stands close around the neck and falls open in front.
    r = math.sqrt((x / 1.05) ** 2 + (z + .016) ** 2); k = clamp((y - 1.475) / .09, 0, 1)
    way = .076 - .006 * k + .020 * k * k
    c = smax(abs(r - way) - .0062, y - 1.565 - .010 * math.cos(a * 2 + 3.14) + .045 * step(.55, 1.0, math.cos(a)), .006); c = smax(c, 1.468 - y, .01)
    c = smin(c, smax(abs(r - way - .010) - .0055, abs(y - 1.495) - .010, .004), .006)
    c = smax(c, -max(abs(a + .10) - .20 - .50 * k, -z), .008)
    return smin(d, c, .008)

@njit(**inl)
def sweep(a, t):
    """How far the skirt stands off at this angle, and its folds."""
    return .010 + .115 * t * (1 + .25 * abs(math.sin(a))) + (.010 + .046 * t) * (wave(a * 4.0 + .9 * math.sin(a * 2 + .6) + .5 * math.sin(t * 4)) - .5) + .006 * t * math.sin(a * 17 + t * 6)
@njit(**fast)
def skirt(x, y, z):
    """Heavy cloth from the waist to the calves, open in front, its edge worn into points."""
    a = math.atan2(x, z + .012); b = abs(a); t = clamp((1.07 - y) / .67, 0, 1.15)
    w, d, c = .156 + .038 * step(0, .25, t), .118 + .034 * step(0, .25, t), -.012
    q = math.sqrt((x / w) ** 2 + ((z - c) / d) ** 2); r = (q - 1) * (w * d) / math.sqrt((w * (z - c) / max(q, 1e-4) / d) ** 2 + (d * x / max(q, 1e-4) / w) ** 2 + 1e-9) * .96
    s = abs(r - sweep(a, t)) - .0050
    hem = .415 + .22 * step(1.5, .5, b) ** 1.5 + .016 * math.sin(a * 9 + 1) + .008 * math.sin(a * 23)
    s = smax(s, hem - y, .005); s = smax(s, y - 1.075, .005)
    s = smax(s, (.36 + .62 * t - b) * .16, .010)
    # A turned edge below.
    return smin(s, smax(abs(r - sweep(a, t) - .003) - .0060, max(hem - y, y - hem - .020), .004) if b > .36 + .62 * t else 9.0, .003) * .8

@njit(**fast)
def breeches(x, y, z):
    s = abs(x); a = math.atan2(s - .095, z)
    d = bone(s, y, z, .092, .97, -.008, .104, .62, .004, .091, .064)
    d = smin(d, bone(s, y, z, .104, .62, .004, .106, .44, -.004, .064, .050), .03)
    d = smin(d, egg(s - .122, y - .80, z + .006, .070, .150, .082), .05)
    d -= .0070 * (wave(y * 30 + 1.6 * math.sin(a + .8) + 1.2 * math.sin(a * 2 + y * 9)) - .5) * (near(y - .66, .07) + .7 * near(y - .90, .06))
    d = smin(d, egg(s, y - 1.00, z + .010, .145, .10, .115), .05)
    return smax(d, .42 - y, .01)

FX = .106
@njit(**fast)
def boots(x, y, z):
    """Tall and laced in front, with a heel."""
    s = abs(x) - FX; fx = s - .05 * max(z, 0); a = math.atan2(s, z + .010)
    leg = bone(s, y, z, -.001, .520, .002, .000, .400, -.014, .0620, .0610); leg = smin(leg, bone(s, y, z, .000, .400, -.014, 0, .135, -.016, .0610, .0410), .05)
    top = .535 + .018 * math.cos(a)
    leg = smax(leg, y - top, .005)
    leg -= .0055 * (wave(y * 52 + 1.1 * math.cos(a)) - .5) * (near(y - .150, .030) + .5 * near(y - .44, .03) * step(.2, -.6, math.cos(a)))
    lip = y - top + .010; leg = smin(leg, math.sqrt((math.sqrt((s + .001) ** 2 + (z - .001) ** 2) - .0620) ** 2 + lip * lip) - .0080, .004)
    foot = egg(fx, y - .074 + .10 * max(z - .03, 0), z - .050, .0440, .046, .122)
    foot = smin(foot, egg(fx, y - .046, z - .112, .0460, .034, .062), .03); foot = smin(foot, egg(fx, y - .086, z + .030, .0390, .056, .046), .03)
    d = smin(leg, foot, .030); d = smax(d, .016 + .030 * step(.07, .02, z) - y, .005)
    # Sole and heel.
    so = smax(egg(fx, 0, z - .046, .0480, 1, .129), abs(y - .012 - .030 * step(.085, .02, z)) - .0075, .004)
    so = min(so, smax(brick(fx, y - .024, z + .036 + .10 * (.04 - y) * .6, .034, .024, .030, .010), -y, .003))
    d = smin(d, so, .003)
    # A tongue with laces across.
    q = smin(leg, foot, .030)
    d = min(d, smax(smax(q - .0030, abs(s) - .0125, .003), max(-z, max(.135 - y, y - top + .02)), .003))
    for i in range(11):
        h = .150 + .033 * i; k = (y - h) + .40 * s * (1 if i % 2 else -1)
        d = min(d, smax(smax(q - .0062, abs(k) - .0028, .0025), max(abs(s) - .0225, -z), .002))
        d = min(d, smax(smax(q - .0058, math.sqrt((abs(s) - .0235) ** 2 + (y - h) ** 2) - .0050, .002), -z, .002))
    return smax(d, -max(bone(s, y, z, -.001, .60, .002, 0, .30, -.012, .0540, .046), .30 - y), .004)

@njit(**inl)
def palm_space(x, y, z):
    """Into the space of the lamplighter's hand, which hers is a narrower copy of."""
    u, v = arm_space(x, y); return .565 + (u - WRIST) / .90, v / .80, (z - SZ) / .84
@njit(**fast)
def glove(x, y, z):
    u, v = arm_space(x, y); w = z - SZ; b = math.atan2(w, v); r = math.sqrt(v * v + w * w)
    # A long gauntlet: close at the wrist, wide and scalloped below the elbow.
    t = clamp((.50 - u) / .17, 0, 1.1)
    R = .0430 + .042 * t ** 1.5 + .0035 * math.sin(b * 6) * t
    edge = .335 + .012 * math.cos(b * 6) + .014 * math.cos(b)
    c = smax(abs(r - R) - .0048, max(edge - u, u - .535), .004)
    c = smin(c, smax(abs(r - R - .002) - .0062, abs(u - edge - .008) - .008, .003), .003)
    wrist = smax(r - .0420, abs(u - .520) - .032, .01) - .0030 * (wave(u * 110 + math.sin(b * 2)) - .5)
    U, V, W = palm_space(x, y, z)
    return hand(U, V, W, smin(c, wrist, .010) / .84) * .82

# What she carries

BX, BY, BZ = 0., 1.225, -.262          # middle of the hive
@njit(**fast)
def hive(x, y, z):
    """A skep: ropes of straw laid in rings and sewn together, with a small door."""
    px, py, pz = x - BX, y - BY, z - BZ
    a = math.atan2(px, -pz); q = math.sqrt(px * px + pz * pz); h = py + .150 + .0032 * a
    t = clamp(h / .360, 0, 1); R = .136 * math.sqrt(max(1 - max((t - .25) / .78, 0) ** 2.3, .0)) - .012 * (1 - min(t / .25, 1)) ** 2
    body = smax(egg(px, py + .050, pz, .134, .222, .134), -.150 - py, .012)
    rope = math.cos(h * 2 * math.pi / .0235)
    body -= .0062 * math.sqrt(max(.5 + .5 * rope, 0)) + .0009 * math.sin(a * 46 + math.floor(h / .0235) * 2.4)
    # Stitches that wander up from ring to ring.
    k = abs(math.sin(a * 11 + h * 26)); body -= .0026 * step(.22, .02, k)
    door = math.sqrt(px * px + ((py + .085) * 1.0) ** 2) - .030
    body = smax(body, -max(door, pz), .006)
    d = body
    d = smin(d, math.sqrt(door * door + (pz + .1310) ** 2) - .0085, .004)
    # A loop on top.
    return smin(d, math.sqrt((math.sqrt(px * px + (py - .176) ** 2) - .020) ** 2 + pz * pz) - .0068, .006)

@njit(**fast)
def harness(x, y, z):
    """Belt, straps over the shoulders."""
    o = trunk(x, y, z) - .014; a = math.atan2(x, z + .004)
    d = smax(abs(o - .010) - .0055, abs(y - 1.090 + .010 * math.cos(a)) - .0270, .004)
    d += .0014 * near(abs(y - 1.090 + .010 * math.cos(a)) - .0205, .0014)
    # A second, loose belt that hangs to her left.
    k = y - 1.030 + .030 * math.sin(a + .3)
    l = smax(abs(o - .018 - .024 * step(1.06, .98, y)) - .0050, abs(k) - .0150, .004)
    d = min(d, l)
    q = under(x, y, z); cx = .104 - .030 * step(1.42, 1.15, y)
    s = smax(abs(q - .0215) - .0050, abs(abs(x) - cx) - .0160, .004); s += .0012 * near(abs(abs(x) - cx) - .0110, .0012)
    d = min(d, smax(s, 1.085 - y, .004))
    c = smax(smax(abs(q - .0230) - .0045, abs(y - 1.345) - .0120, .004), abs(x) - cx, .004)
    d = min(d, max(c, -z))
    return d
@njit(**fast)
def board(x, y, z):
    """What the hive stands on, and the two straps around it."""
    d = 9.0
    px, py, pz = x - BX, y - BY, z - BZ; e = smax(egg(px, py + .050, pz, .134, .222, .134), -.150 - py, .012)
    for h in (-.030, .085): d = min(d, smax(abs(e - .0075) - .0040, abs(py - h) - .0110, .003))
    b = can(px, py + .163, pz - .004, .146, .0100, .006)
    return min(d, b)

JAR = ((.166, 1.000, .118, .031, .041), (.222, .985, .030, .027, .035), (-.170, .995, .112, .025, .031))
@njit(**inl)
def jar(x, y, z, r, h):
    """A glass: round shoulders and a neck."""
    return smin(can(x, y, z, r, h, r * .35), can(x, y - h, z, r * .72, .008, .003), .006)
@njit(**fast)
def honey(x, y, z):
    """Honey in the jars."""
    d = 9.0
    for j in range(3):
        a, b, c, r, h = JAR[j]; d = min(d, jar(x - a, y - b, z - c, r, h))
    return d
@njit(**fast)
def door(x, y, z):
    """The light in the door of the hive."""
    return egg(x - BX, y - BY + .085, z - BZ + .108, .029, .029, .012)
@njit(**fast)
def brass(x, y, z):
    """Buckles and toggles, lids and hoops of the jars, a bee on her collar; and the smoker."""
    d = 9.0
    for j in range(3):
        a, b, c, r, h = JAR[j]; px, py, pz = x - a, y - b, z - c
        d = min(d, can(px, py - h - .011, pz, r * .84, .0085, .003)); g = math.atan2(px, pz); d += 0
        for k in (-1, 1): d = min(d, ring(px, py - k * h * .72, pz, r + .0005, .0030))
        for i in range(4):
            e = i * math.pi / 2 + .6; d = min(d, bone(px, py, pz, (r + .001) * math.sin(e), -h, (r + .001) * math.cos(e), (r + .001) * math.sin(e), h * .8, (r + .001) * math.cos(e), .0024, .0024))
        d = min(d, can(px, py + h, pz, r * .95, .005, .003)); d = min(d, math.sqrt((math.sqrt(px * px + (py - h - .026) ** 2) - .010) ** 2 + pz * pz) - .0022)
    # Buckle: a comb of seven cells.
    zz = front(0, 1.082) + .032
    for i in range(7):
        bx, by = (0., 0.) if i == 0 else (.0205 * math.sin(i * math.pi / 3), .0205 * math.cos(i * math.pi / 3))
        p, q = abs(x - bx), abs(y - 1.080 - by); h = max(q * .5 + p * .8660254, q); h = max(p * .5 * 0 + max(p, p * .5 + q * .8660254), 0.)
        d = min(d, max(max(h - .0118, .0078 - h), abs(z - zz) - .0045)); d = min(d, max(h - .0110, abs(z - zz + .002) - .0022))
    # Toggles down the edge of the jacket.
    for i in range(5):
        h = 1.150 + .062 * i; cx = -.070 + .05 * max(h - 1.2, 0) + .020; cz = front(cx, h) + .026
        d = min(d, bone(x, y, z, cx - .017, h + .002, cz - .004, cx + .017, h - .002, cz, .0062, .0062)); d = min(d, bone(x, y, z, cx - .004, h, cz + .001, cx + .004, h, cz + .001, .0075, .0075))
    # Buckles of the straps.
    cx = .104 - .030 * step(1.42, 1.15, 1.300); cz = front(cx, 1.300) + .035; hx, hy, hz = spin(abs(x) - cx, 0, 0)[0], y - 1.300, z - cz
    hx, hz = spin(hx, hz, -.45); d = min(d, max(brick(hx, hy, hz, .0215, .0155, .0050, .004), -brick(hx, hy, hz, .0150, .0092, .03, .002)))
    # The bee: body, wings.
    bx, by, bz = x - .052, y - 1.452, z - front(.052, 1.452) - .024; bx, by = spin(bx, by, .5)
    b = smin(egg(bx, by + .008, bz, .0075, .0125, .0065), ball(bx, by - .008, bz, .0062), .003) + .0009 * math.cos(by * 1400)
    w = min(egg(abs(bx) - .0125, by - .002 - .3 * (abs(bx) - .012), bz + .001, .0120, .0055, .0020), egg(abs(bx) - .0100, by + .0065, bz + .001, .0085, .0042, .0018)); d = min(d, min(b, w))
    # Plates at the edge of the gauntlets: three cells.
    u, v = arm_space(x, y); w = z - SZ
    for i in range(3):
        p, q = abs(w - (i - 1) * .0265), abs(u - .405 + (.0155 if i == 1 else 0) + .008); h = max(q, q * .5 + p * .8660254)
        R = v - (.0430 + .042 * clamp((.50 - u) / .17, 0, 1.1) ** 1.5) * math.sqrt(max(1 - (w / .09) ** 2, .2))
        d = min(d, smax(h - .0145, abs(R - .0040) - .0042, .003)); d = smax(d, -max(h - .0085, abs(R - .0085) - .0030), .001)
    # Hinge of the smoker, its spout and hoops.
    px, py, pz = smoker_space(x, y, z)
    for h in (-.050, .0, .050): d = min(d, smax(abs(math.sqrt(px * px + pz * pz) - .0375) - .0030, abs(py - h) - .0060, .002))
    t = clamp((py - .060) / .075, 0, 1); d = min(d, smax(math.sqrt((px - .050 * t * t) ** 2 + pz * pz) - mix(.0385, .0115, t ** .7), abs(py - .0975) - .0375, .003) * .8)
    return d
@njit(**inl)
def smoker_space(x, y, z):
    px, py, pz = x + .226, y - .980, z + .020
    px, py = spin(px, py, .16); px, pz = spin(px, pz, .9)
    return px, py, pz
@njit(**fast)
def iron(x, y, z):
    """The can of the smoker with its bellows, and a grille before the fire."""
    px, py, pz = smoker_space(x, y, z); a = math.atan2(px, pz)
    d = can(px, py, pz, .0360, .062, .006)
    for i in range(9): s = math.sin(i * .6981); c = math.cos(i * .6981); d = smax(d, -ball(px - .037 * s, py + .034, pz - .037 * c, .0050), .002)
    d = min(d, can(px, py + .066, pz, .0390, .005, .003))
    # Hook over the belt.
    d = min(d, bone(px, py, pz, -.040, .020, 0, -.052, .085, 0, .0045, .0045))
    # Bellows: two boards and the folds between.
    for s in (-1, 1): d = min(d, brick(px + .078 + s * .016, py + .004 - .3 * (px + .078) * 0, pz, .0035, .056, .036, .003))
    return d
@njit(**fast)
def bellows(x, y, z):
    px, py, pz = smoker_space(x, y, z); k = .0035 * math.cos(px * 900)
    return brick(px + .078, py + .004, pz, .0150, .051 + k, .031 + k, .006) * .8
