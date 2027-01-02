"""The bellfounder's body: a mountain of a woman in a split leather apron, one arm in iron, and the bell that cracked on the day it was cast on her back."""
from flesh import *
SX, SY, SZ = .315, 1.585, -.030; AX, AY = .5736, -.8192; UPPER, WRIST, HAND = .315, .600, 1.34
TORSO = np.array([[.30, .300, .270, -.005], [.55, .292, .258, -.005], [.80, .276, .238, -.010], [.92, .288, .252, .000], [1.04, .298, .266, .012], [1.16, .288, .258, .020], [1.30, .306, .250, .018], [1.43, .326, .238, .000],
                  [1.53, .300, .205, -.022], [1.60, .215, .160, -.030], [1.66, .140, .124, -.018], [1.72, .112, .112, .000]])
TORSO[:, 1] *= np.array([1, 1, 1.03, 1.06, 1.08, 1.08, 1.06, 1.04, 1.03, 1, 1, 1]); TORSO[:, 2] *= np.array([1, 1, 1.02, 1.05, 1.08, 1.07, 1.05, 1.04, 1.02, 1, 1, 1])
LEG = ((.150, .930, -.010), (.166, .500, .006), (.172, .098, -.022), (.176, .030, .118))

@njit(**fast)
def trunk(x, y, z): return hull(TORSO, x, y, z)
@njit(**inl)
def arm_space(x, y):
    dx, dy = abs(x) - SX, y - SY; return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def flesh_arm(u, v, w):
    """An arm that has lifted a foundry's worth of bronze."""
    d = ball(u - .010, v + .004, w, .132); d = smin(d, bone(u, v, w, .03, -.006, 0, UPPER, 0, -.004, .100, .080), .06)
    d = smin(d, egg(u - .165, v + .018, w - .034, .125, .072, .070), .035); d = smin(d, egg(u - .175, v - .008, w + .040, .130, .074, .066), .035)
    d = smin(d, egg(u - UPPER - .100, v + .004, w + .004, .150, .088, .082), .05); return smin(d, bone(u, v, w, UPPER + .1, 0, 0, WRIST, 0, .004, .066, .055), .04)
@njit(**fast)
def under(x, y, z):
    u, v = arm_space(x, y); return smin(smax(trunk(x, y, z), y - 1.625, .07), smax(flesh_arm(u, v, z - SZ) - .006, y - 1.70, .05), .09)

@njit(**fast)
def shirt(x, y, z):
    """Heavy linen, its sleeves rolled up over the muscle and its collar open."""
    a = math.atan2(x, z); u, v = arm_space(x, y); w = z - SZ; b = math.atan2(w, v); s = 1.0 if x > 0 else -1.0
    t = trunk(x, y, z) - .010 - .010 * (wave(a * 9 + 1.4 * math.sin(a * 2 + y * 6)) - .5) * near(y - 1.08, .10) - .008 * (wave((y * 24 + abs(x) * 17 + 1.1 * math.sin(x * 8))) - .5) * step(1.2, 1.3, y) * step(1.56, 1.46, y) * step(.08, .17, abs(x))
    t = smax(t, y - 1.635, .03); m = flesh_arm(u, v, w) - .010; m -= .009 * (wave(b * 5 + .7) - .45) * near(u - .05, .05) + .008 * (wave(u * 52 + math.sin(b + s * .7)) - .5) * step(.05, .11, u)
    m = smax(m, u - .150, .01); d = smin(t, m, .075)
    # The roll, turned over three times and not very evenly.
    r = flesh_arm(u, v, w); k = u - .150 - .014 * math.sin(b + .5 * s)
    for i in range(3): d = smin(d, math.sqrt((r - .012 - .003 * (i == 1)) ** 2 + (k - .018 * i + .018) ** 2) - .0155, .004)
    # A neck that stands open, with a turned edge.
    R = math.sqrt((x / 1.12) ** 2 + (z + .004) ** 2); h = 1.660 + .020 * math.cos(a * 2 + 3.14) - .11 * step(.45, 1.0, math.cos(a)) * step(.0, .12, z); c = smax(abs(R - .125 - .30 * max(y - 1.62, 0)) - .0085, abs(y - h + .035) - .040, .006)
    d = smin(d, c, .020); d = smax(d, -max(abs(x) - .004 - .46 * max(y - 1.47, 0), max(1.47 - y, .05 - z)), .008)
    hollow = max(trunk(x, y, z) + .006, 1.55 - y); return smax(d, -max(hollow, R - .116), .006)
@njit(**fast)
def chest(x, y, z):
    """What the open collar shows."""
    return smax(smin(trunk(x, y, z) + .002, bone(x, y, z, 0, 1.55, -.02, 0, 1.75, .03, .125, .092), .06), max(1.42 - y, max(y - 1.72, .0 - z)), .01)
@njit(**fast)
def arms(x, y, z):
    u, v = arm_space(x, y); w = z - SZ; return smax(flesh_arm(u, v, w), max(.10 - u, u - .58), .01)

@njit(**inl)
def split(x, y):
    """Half of the gap between the two halves of the apron."""
    return abs(x + .012) - .003 - .17 * max(.74 - y, 0.0)
@njit(**inl)
def apron_way(a, y):
    """How far the apron stands off the body."""
    low = step(.96, .36, y); return .030 + .050 * low + .020 * low * math.sin(a * 5 + .7) + .012 * low * math.sin(a * 9 + y * 7)
@njit(**fast)
def apron(x, y, z):
    """Thick hide from the chest to the shins, split for the stride, burnt at its edge."""
    a = math.atan2(x, z); b = abs(a); o = trunk(x, y, z) - apron_way(a, y); hem = .345 + .020 * math.sin(a * 6 + 1) + .012 * math.sin(a * 17) + .10 * step(.9, 1.7, b)
    d = abs(o) - .0075; side_ = (abs(x) - .155 - .12 * step(1.36, 1.16, y)) if y > 1.16 else (b - mix(1.62, 1.50, step(1.16, .4, y))) * .22
    e = smax(smax(side_, hem - y, .03), y - 1.475 - .02 * math.cos(x * 20), .02); d = smax(d, e, .005); d = smax(d, -max(-z, max(y - .74, -split(x, y)) if False else max(split(x, y), y - .74)) if z > 0 else d, .006)
    # A seam along the edge, and patches with stitches.
    d += .0022 * near(e + .018, .0022); px, py = x - .135, y - .83; q = max(abs(px) - .060, abs(py) - .070); d = smin(d, smax(abs(o - .009) - .0045, q, .004), .002) if z > 0 else d
    px, py = spin(x + .16, y - .56, .18); q = max(abs(px) - .050, abs(py) - .050); return smin(d, smax(abs(o - .009) - .0040, q, .004), .002) if z > 0 else d
@njit(**fast)
def breeches(x, y, z):
    s = abs(x); a = math.atan2(s - .15, z); d = bone(s, y, z, .140, .96, -.006, .166, .50, .006, .138, .110); d = smin(d, bone(s, y, z, .166, .50, .006, .172, .30, -.008, .110, .100), .03)
    d -= .012 * (wave(y * 26 + 1.6 * math.sin(a + .8) + 1.2 * math.sin(a * 2 + y * 9)) - .5) * (near(y - .46, .09) + .6 * near(y - .76, .09)); d = smin(d, egg(s, y - .98, z - .004, .245, .11, .215), .05); return smax(d, .27 - y, .01)
FX = .172
@njit(**fast)
def boots(x, y, z):
    s = abs(x) - FX; d, leg, foot = boot(s, y, z, .098, .400, .108, 1.34, .020, 1.16); a = math.atan2(s, z + .01)
    d -= .007 * (wave(y * 42 + 1.1 * math.cos(a)) - .5) * near(y - .185, .045); d = smin(d, math.sqrt((math.sqrt(s * s + z * z) - .108) ** 2 + (y - .398) ** 2) - .0115, .006)
    for h in (.325, .245): d = min(d, smax(smin(leg, foot, .03) - .0105, abs(y - h - .012 * math.cos(a * 2)) - .0165, .004))
    so = smax(egg(s - .05 * max(z, 0), 0, z - .062, .066, 1, .176), abs(y - .019) - .0185, .006); d = min(d, so); d = smax(d, -max(bone(s, y, z, 0, .5, 0, 0, .28, -.01, .096, .088), .28 - y), .004); return d

@njit(**fast)
def glove(x, y, z):
    u, v = arm_space(x, y); w = z - SZ; b = math.atan2(w, v); r = math.sqrt(v * v + w * w); edge = (.475 if x < 0 else .55) + .010 * math.cos(b)
    c = smax(abs(r - .064 - .16 * max(.55 - u, 0)) - .0060, max(edge - u, u - .60), .005); c = smin(c, smax(abs(r - .066 - .16 * max(.55 - u, 0)) - .0085, abs(u - edge - .010) - .010, .004), .003)
    k = smax(r - .058, abs(u - .588) - .036, .01) - .0036 * (wave(u * 95 + math.sin(b * 2)) - .5); return hand(.565 + (u - WRIST) / HAND, v / HAND, w / HAND, smin(c, k, .010) / HAND) * HAND
@njit(**fast)
def straps(x, y, z):
    """What holds the bell: a harness as broad as a hand, and a belt; and straps around her bare arm."""
    o = trunk(x, y, z) - .014; a = math.atan2(x, z); q = under(x, y, z); s = abs(x); cx = .205 - .060 * step(1.48, 1.10, y)
    d = smax(abs(o - .032) - .0075, abs(y - 1.000 + .016 * math.cos(a)) - .0400, .005); d += .0018 * near(abs(y - 1.000 + .016 * math.cos(a)) - .032, .0018)
    k = smax(abs(q - .030 - (.014 if z > 0 and y < 1.5 else 0.)) - .0070, abs(s - cx) - .0290, .005); k += .0018 * near(abs(s - cx) - .0225, .0018); d = min(d, smax(k, 1.02 - y, .004))
    c = smax(smax(abs(q - .044) - .0065, abs(y - 1.345) - .0210, .005), s - cx, .004); d = min(d, max(c, -z))
    u, v = arm_space(x, y); w = z - SZ
    if x < 0:
        b = math.atan2(w, v); m = flesh_arm(u, v, w)
        for i in range(4): d = min(d, smax(abs(m - .003) - .0042, abs(u - .400 - .034 * i - .012 * math.sin(b + i * 2.1)) - .0125, .003))
    else: d = min(d, smax(abs(flesh_arm(u, v, w) - .003) - .0045, min(abs(u - .255), abs(u - .30)) - .011, .003))
    return d

@njit(**fast)
def iron(x, y, z):
    """Plates around her left arm, that the heat has turned blue, and the ladle on her hip."""
    u, v = arm_space(x, y); w = z - SZ; d = 9.0
    if x > 0:
        b = math.atan2(w, v); m = flesh_arm(u, v, w)
        for i in range(4):
            a0 = .345 + .058 * i; t = (u - a0) / .070; sh = smax(abs(m - .0155 + .010 * t - .003 * math.cos(b * 2)) - .0042, abs(t - .5) * .070 - .035, .003); sh = smin(sh, smax(abs(m - .0185) - .0052, abs(u - a0 - .006) - .0060, .003), .002); d = min(d, sh)
        # A plate that stands up beside the elbow.
        e = egg(u - .310, v - .070, w, .078, .034, .070); d = min(d, smax(abs(e) - .0050, -(v - .062), .004)); U, V, W = .565 + (u - WRIST) / HAND, v / HAND, w / HAND
        for i in range(4): d = min(d, egg(U - .690 - .004 * (i == 1), V - .019, W - .0435 + .0285 * i, .0175, .0110, .0125) * HAND)
        d = min(d, smax(abs(brick(U - .628, V + .002, W - .002, .062, .0300, .058, .024) - .006) - .0030, max(.010 - V, abs(U - .628) - .050), .003) * HAND)
    # The ladle.
    px, py, pz = x + .345, y - .890, z - .05; px, py = spin(px, py, -.10); l = smax(abs(egg(px, py + .215, pz, .062, .058, .062)) - .0045, py + .200, .004); l = min(l, ring(px, py + .200, pz, .060, .0060)); l = min(l, bone(px, py, pz, 0, -.20, .060, 0, .16, .030, .0078, .0070)); l = min(l, math.sqrt((math.sqrt((pz - .018) ** 2 + (py - .165) ** 2) - .017) ** 2 + px * px) - .0062)
    return min(d, l)

# The bell

TOPY, TOPZ, LEAN = 1.735, -.440, .17
PROFILE = np.array([[-.01, .292, 0], [.00, .290, 0], [.03, .272, 0], [.08, .234, 0], [.15, .200, 0], [.25, .172, 0], [.36, .156, 0], [.43, .140, 0], [.475, .108, 0], [.500, .050, 0], [.505, .010, 0]])
@njit(**inl)
def bell_space(x, y, z):
    """Above the mouth of the bell, and out from its middle."""
    py, pz = y - TOPY, z - TOPZ; py, pz = spin(py, pz, LEAN); return x, py + .505, pz
@njit(**inl)
def crack(h):
    """The way the crack takes upwards, as an angle."""
    return .55 + .10 * math.sin(h * 38) + .05 * math.sin(h * 83 + 1) + .5 * h
@njit(**fast)
def shell(px, h, pz):
    r = math.sqrt(px * px + pz * pz); return max((r - table(PROFILE, 1, clamp(h, 0, .505))) * .90, h - .505)
@njit(**fast)
def bell(x, y, z):
    px, h, pz = bell_space(x, y, z); a = math.atan2(px, -pz); o = shell(px, h, pz); q = o
    for l, k in ((.060, .0050), (.075, .0032), (.325, .0036), (.392, .0036), (.405, .0026)): q -= k * near(h - l, .0045)
    # Letters nobody can read, and a wreath of leaves on the waist.
    i = math.floor(a * 9); f = a * 9 - i - .5; j = int(i) + 50; g = min(abs(f) - .10, abs(h - .358 - .011 * (luck(j, 1, 1) - .5)) - .005) if luck(j, 2, 2) > .4 else min(abs(abs(f) - .18) - .08, abs(h - .358 - .018 * (luck(j, 3, 1) - .5)) - .004)
    q -= .0042 * step(.03, -.03, g * 1.0) * step(.022, .018, abs(h - .358)); l = a * 7; q -= .0055 * step(.0, .35, math.cos(l + 60 * (h - .20) * (1 if math.sin(l * .5) > 0 else -1)) - .5) * step(.030, .018, abs(h - .205))
    d = smax(q, -max(o + .026, h - .445), .008); d = smax(d, -h, .006)
    c = (abs(a - crack(h)) * table(PROFILE, 1, clamp(h, 0, .5)) - .0035 - .016 * max(1 - h / .36, 0) ** 1.3); d = smax(d, -max(c, h - .345), .003)
    c = abs(a - crack(.17) - (h - .17) * 2.4 - .07 * math.sin(h * 70)) * .2 - .004; d = smax(d, -max(c, abs(h - .22) - .05), .003)
    # The ear it hangs on.
    return smin(d, smax(math.sqrt((math.sqrt(px * px + (h - .505) ** 2) - .030) ** 2 + pz * pz) - .0145, .49 - h, .004), .01)
@njit(**fast)
def heat(x, y, z):
    """Bronze that never cooled, behind the crack."""
    px, h, pz = bell_space(x, y, z); a = math.atan2(px, -pz); o = shell(px, h, pz); d = abs(o + .019) - .0045; return smax(smax(d, abs(a - .78) * .17 - .100, .006), max(.004 - h, h - .365), .005)
@njit(**fast)
def clapper(x, y, z):
    px, h, pz = bell_space(x, y, z); return smin(bone(px, h, pz, 0, .42, 0, 0, .0, 0, .010, .014), smin(ball(px, h + .010, pz, .042), bone(px, h, pz, 0, -.03, 0, 0, -.085, 0, .016, .012), .02), .02)
@njit(**fast)
def yoke(x, y, z):
    """Oak: the beam the bell hangs from, and two posts that carry it."""
    px, py, pz = x, y - 1.800, z - TOPZ + .010; s = abs(px); d = brick(px, py - .030 * math.cos(px * 5.5) + .020, pz, .345, .050 - .016 * step(.18, .34, s), .050, .010)
    d -= .0016 * math.sin(py * 210 + 6 * math.sin(px * 7) + pz * 60); d = smax(d, -(max(abs(py - .046 + .2 * (s - .2)) - .004, abs(s - .21) - .05)), .002); p = brick(s - .205, y - 1.47, z + .292 + .020 * (y - 1.47), .026, .300, .019, .006); p -= .0012 * math.sin(x * 260 + 5 * math.sin(y * 9)); d = min(d, p)
    return min(d, bone(s, y, z, .205, 1.72, -.30, .205, 1.79, -.41, .022, .024))
@njit(**fast)
def bands(x, y, z):
    """Iron around the oak."""
    px, py, pz = x, y - 1.800, z - TOPZ + .010; s = abs(px); b = brick(px, py - .030 * math.cos(px * 5.5) + .020, pz, .345, .050 - .016 * step(.18, .34, s), .050, .010); d = smax(abs(b - .003) - .0042, min(abs(s - .065), abs(s - .300)) - .0140, .003)
    for h in (1.245, 1.60): d = min(d, smax(abs(brick(s - .205, y - h, z + .292 + .020 * (y - 1.47), .026, .3, .019, .006) - .002) - .004, abs(y - h) - .014, .003))
    for i in (-1, 1): d = min(d, egg(s - .065, py - .004, pz + i * .057, .0075, .0075, .006)); d = min(d, egg(s - .300, py + .012, pz + i * .055, .0075, .0075, .006))
    # A cross bar that lies on her back.
    return min(d, bone(s, y, z, 0, 1.25, -.300, .205, 1.25, -.300, .012, .012))
@njit(**fast)
def brass(x, y, z):
    """The buckle, a small bell in relief; studs of the apron and rings on the straps."""
    d = 9.0; zz = ahead(TORSO, 0, 1.0) + .058; px, py, pz = x, y - .986, z - zz; q = math.sqrt(px * px + py * py); e = smax(q - .064, abs(pz) - .0090, .005); e = smin(e, math.sqrt((q - .058) ** 2 + (pz - .007) ** 2) - .0078, .003); h = (py + .036) / .072; k = .034 - .020 * step(.0, .55, h) - .012 * step(.75, 1.0, h)
    e = smin(e, smax(smax(abs(px) - k, abs(h - .5) * .072 - .036, .004), abs(pz - .011) - .0070, .004), .002); d = min(d, smin(e, ball(px, py + .042, pz - .012, .0085), .002))
    for cy in (1.43, 1.20):
        cx = .205 - .060 * step(1.48, 1.10, cy); cz = ahead(TORSO, cx, cy) + .066; bx, bz = spin(abs(x) - cx, z - cz, -.55); d = min(d, max(brick(bx, y - cy, bz, .038, .0270, .0075, .006), -brick(bx, y - cy, bz, .0270, .0160, .03, .004)))
    for i in range(3): cx = .142 - .005 * i; cy = 1.455 - .0 * i; d = min(d, ball(abs(x) - .140, y - 1.450 + .12 * i, z - ahead(TORSO, .140, 1.450 - .12 * i) - .036, .0125)) if i < 1 else d
    return d
