"""The kite flyer's body: lean and light, in a short jacket with wide sleeves and trousers that catch the wind, with two wings of paper and bamboo on the back."""
from flesh import *
SX, SY, SZ = .165, 1.415, -.014; AX, AY = .5736, -.8192; UPPER, WRIST, HAND = .275, .530, 1.02
TORSO = np.array([[.70, .150, .120, -.004], [.84, .160, .122, -.008], [.94, .152, .114, -.004], [1.03, .132, .102, .002], [1.12, .134, .104, .004], [1.22, .154, .114, .004], [1.31, .164, .110, -.002], [1.39, .150, .094, -.012], [1.44, .104, .072, -.014], [1.49, .060, .060, -.008], [1.56, .052, .054, .002]])
LEG = ((.086, .880, -.004), (.098, .485, .008), (.104, .090, -.018), (.108, .026, .104))
@njit(**fast)
def trunk(x, y, z): return hull(TORSO, x, y, z)
@njit(**inl)
def arm_space(x, y):
    dx, dy = abs(x) - SX, y - SY; return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def flesh_arm(u, v, w):
    d = ball(u - .004, v + .002, w, .060); d = smin(d, bone(u, v, w, .02, -.002, 0, UPPER, 0, -.002, .046, .037), .03); d = smin(d, egg(u - .130, v + .006, w - .012, .085, .040, .037), .02)
    d = smin(d, egg(u - UPPER - .075, v, w, .100, .041, .040), .025); return smin(d, bone(u, v, w, UPPER + .06, 0, 0, WRIST + .02, 0, .002, .032, .0255), .03)
@njit(**fast)
def under(x, y, z):
    u, v = arm_space(x, y); return smin(smax(trunk(x, y, z), y - 1.45, .04), smax(flesh_arm(u, v, z - SZ), y - 1.48, .04), .05)
@njit(**fast)
def arms(x, y, z):
    u, v = arm_space(x, y); w = z - SZ; return smax(flesh_arm(u, v, w), max(.16 - u, u - .545), .006)
@njit(**fast)
def hands(x, y, z):
    u, v = arm_space(x, y); U, V, W = .565 + (u - WRIST) / HAND, v / HAND, (z - SZ) / HAND; return hand(U, V, W, smax(math.sqrt((V * 1.05) ** 2 + (W * .92) ** 2) - .0275, abs(U - .555) - .035, .01)) * HAND
@njit(**fast)
def shirt(x, y, z):
    """Bands of linen wound around the chest."""
    a = math.atan2(x, z); k = y * 27 + .35 * math.sin(a * 2 + .5) + .8 * x; f = k - math.floor(k); d = trunk(x, y, z) - .0035 - .0045 * f - .0012 * math.sin(a * 9 + math.floor(k) * 2.1) * f; top = 1.345 + .03 * abs(x) / .15; return smax(d, max(1.0 - y, y - top), .006)
@njit(**fast)
def chest(x, y, z): return smax(smin(smax(trunk(x, y, z), 1.28 - y, .01), bone(x, y, z, 0, 1.43, -.012, 0, 1.53, .004, .056, .050), .03), y - 1.535, .01) + .0030 * near(x, .004) * step(.03, .06, z) - .0
@njit(**inl)
def sleeve(u, v, w):
    """Cut wide, hanging open below the arm."""
    t = clamp(u / .36, 0, 1); return math.sqrt(((v + .030 * t) / (1 + .42 * t)) ** 2 + w * w) - mix(.061, .078, t)
@njit(**fast)
def jacket(x, y, z):
    a = math.atan2(x, z + .004); b = abs(a); o = trunk(x, y, z); u, v = arm_space(x, y); w = z - SZ; c = math.atan2(w, v); low = step(1.22, 1.00, y)
    way = .017 + .050 * low + .018 * low * (wave(a * 6 + .8 * math.sin(a * 2)) - .5) + .006 * (wave(y * 21 + a * 3) - .5) * step(1.05, 1.15, y) * step(1.40, 1.33, y)
    edge = .30 + .30 * step(1.12, 1.44, y) + .55 * low; hem = 1.005 + .050 * step(1.2, .2, b) + .008 * math.sin(a * 8)
    m = sleeve(u, v, w) - .006 * (wave(c * 4 + 1.1 * math.sin(u * 9)) - .4) * step(.10, .30, u) - .007 * (wave(u * 40 + 1.3 * math.sin(c)) - .5) * near(u - .11, .06); cuff = .335 + .012 * math.sin(c * 2)
    S = smin(o - way, smax(m, max(-.005 - u, u - cuff), .03), .035); t = smax(abs(S) - .0055, max((edge - b) * .13, max(hem - y, y - 1.475)), .005); t = smax(t, -smax(m + .006, .25 - u, .006), .004); t = smax(t, u - cuff if m < .012 and u > .25 else -1., .003); d = smax(t, -max(math.sqrt(x * x + (z + .012) ** 2) - .088, 1.38 - y), .006)
    # A border along every edge.
    q = (b - edge) * .13; e = smax(abs(o - way - .001) - .0092, max(-q, max(q - .0165, max(hem - y, y - 1.440))), .004); d = smin(d, e if z > -.02 else 9.0, .002); e = smax(abs(m) - .0085, max(.305 + .012 * math.sin(c * 2) - u, u - .340 - .012 * math.sin(c * 2)), .004); d = smin(d, e, .002)
    e = smax(abs(o - way) - .0085, max((edge - b) * .13, max(hem - y, y - hem - .024)), .004); return smin(d, e, .002)
@njit(**fast)
def trousers(x, y, z):
    """Wide and light, gathered below the knee."""
    s = abs(x); k = clamp((y - .33) / .60, 0, 1); cx = mix(.112, .100, k); r = .058 + .078 * math.sin(math.pi * clamp(k, 0, 1) ** .72) ** .75 + .030 * k; a = math.atan2(s - cx, z - .004); fold = wave(a * 6 + .9 * math.sin(a * 2 + 1) + .5 * math.sin(y * 9)); q = math.sqrt((s - cx) ** 2 + ((z - .002 + .018 * math.sin(math.pi * k)) * .95) ** 2)
    d = (q - r - .020 * (fold - .5) * step(.0, .25, k) * step(1.0, .8, k) - .011 * (wave(y * 30 + 1.5 * math.sin(a + .6)) - .5) * near(y - .42, .06)) * .82; d = smax(d, max(.335 - y, y - .93), .012); d = smax(d, .005 - s, .016); return smin(d, smax(hull(TORSO, x, y, z) - .012 - .004 * wave(math.atan2(x, z) * 12), max(.80 - y, y - 1.03), .01), .045)
@njit(**fast)
def wraps(x, y, z):
    """Cloth wound around shins and wrists."""
    s = abs(x) - .1035; a = math.atan2(s, z + .008); k = y * 30 + a / 6.283 * (1 if x > 0 else -1); f = k - math.floor(k); d = bone(s, y, z, -.003, .36, .000, 0, .10, -.016, .0520, .0340); d = smin(d, egg(s, y - .275, z + .018, .046, .085, .050), .02) - .003 - .0045 * f; d = smax(d, max(.085 - y, y - .362), .005); d = smin(d, math.sqrt((math.sqrt((s + .003) ** 2 + z * z) - .060) ** 2 + (y - .350) ** 2) - .0085, .004)
    u, v = arm_space(x, y); w = z - SZ; c = math.atan2(w, v); k = u * 34 + c / 6.283; f = k - math.floor(k); e = flesh_arm(u, v, w) - .0025 - .0040 * f; e = smax(e, max(.385 - u, u - .548), .004); return min(d, e)
@njit(**fast)
def boots(x, y, z):
    """Soft shoes with turned-up noses, tied at the ankle."""
    s = abs(x) - .104; up = .030 * step(.12, .20, z); d, leg, foot = boot(s, y - up, z, .088, .150, .046, .93, .010, .84); d = smax(d, -max(bone(s, y, z, 0, .2, 0, 0, .11, -.012, .040, .038), .11 - y), .004); d = smin(d, math.sqrt((math.sqrt(s * s + (z + .008) ** 2) - .047) ** 2 + (y - .148) ** 2) - .0085, .004)
    so = smax(egg(s - .05 * max(z, 0), 0, z - .044, .0430, 1, .120), abs(y - up - .008) - .0085, .004); d = min(d, so); c = abs(s - .05 * max(z, 0)); h = .118 - .62 * max(z - .010, 0)
    for i in range(3): d = smin(d, smax(smin(leg, foot, .03) - .0055, abs(y - up - .070 - .020 * i - (.30 - .05 * i) * (.06 - z) * 0 - .25 * (z - .04)) - .0065, .003) if z > -.03 else 9.0, .003)
    return smax(d, -y, .003)
@njit(**fast)
def sash(x, y, z):
    """Wound twice, knotted on the left."""
    a = math.atan2(x, z); o = trunk(x, y, z); d = 9.0
    for i in range(2): h = (.985, 1.030)[i] + .010 * math.sin(a * (1 + i) + i * 2); d = smin(d, smax(abs(o - .026 - .004 * i) - .011 - .0022 * math.sin(y * 340 + a * 3 + i), abs(y - h) - .027, .010), .004)
    px, py, pz = x - .118, y - 1.005, z - .098; d = smin(d, egg(px, py, pz, .030, .026, .024) - .003 * math.sin(px * 220 + py * 160), .006)
    for i in range(2): cx = px - .012 + .045 * i; h = -.215 - .05 * i; k = clamp(-py / .24, 0, 1); d = smin(d, smax(abs(pz + .004 - .020 * k - .010 * math.sin(cx * 80 + 3 * k + i * 2)) * .8 - .0052, max(abs(cx + .018 * k) - .016 - .016 * k, max(py - .005, h - py)), .004), .006)
    return d
SCARF_L = ((.045, 1.455, -.085), (.060, 1.270, -.215), (.050, 1.000, -.285), (.062, .700, -.310)); SCARF_R = ((-.040, 1.455, -.085), (-.045, 1.300, -.235), (-.060, 1.090, -.315), (-.045, .860, -.340))
@njit(**fast)
def scarf(x, y, z):
    a = math.atan2(x, z); r = math.sqrt((x / 1.08) ** 2 + (z - .008) ** 2); d = 9.0
    for i in range(3): h = 1.452 + .022 * i - .030 * math.cos(a + .25 * i) + .007 * math.sin(a * 3 + i * 2); d = smin(d, math.sqrt(((r - .092 + .007 * i + .004 * math.sin(a * 5 + i * 2)) / 1.25) ** 2 + (y - h) ** 2) - .0165 + .0026 * math.sin(a * 4 + y * 150 + i), .006)
    for g in (0, 1):
        for i in range(3):
            p, q = (SCARF_L, SCARF_R)[g][i], (SCARF_L, SCARF_R)[g][i + 1]; t = (p[1] - y) / (p[1] - q[1]); lo = 0.0 if i else -.15; hi = 1.0 if i < 2 else 1.06
            if t < lo - .2 or t > hi + .2: continue
            c = clamp(t, -.1, 1.06); cx, cz = mix(p[0], q[0], c), mix(p[2], q[2], c); way = i + c; w = .020 + .013 * way; f = x - cx; d = smin(d, smax(abs(z - cz - .016 * math.sin(f * 75 + way * 2.2 + g) * min(way, 1.2)) * .72 - .0048, max(abs(f) - w, max(t - hi, lo - t) * .25), .004), .004)
    return d
@njit(**fast)
def straps(x, y, z):
    """Two belts that cross on the chest and hold the wings, a belt for the reel."""
    o = trunk(x, y, z); s = abs(x); way = .0245 if z > 0 else .0285; d = 9.0
    for g in (-1, 1): k = (x * g + .085 - (1.40 - y) * .46) * .90; d = min(d, smax(abs(o - way - .006 * step(1.2, 1.05, y)) - .0042, max(abs(k) - .0125, max(1.045 - y, y - 1.44)), .003))
    return d
@njit(**fast)
def reel(x, y, z):
    """The reel for his string, on the right hip."""
    px, py, pz = x + .172, y - .955, z - .030; px, pz = spin(px, pz, .15); r = math.sqrt(py * py + pz * pz); d = smax(r - .056 - .004 * math.cos(math.atan2(py, pz) * 8), abs(abs(px + .020) - .026) - .0052, .003); d = min(d, max(r - .020, abs(px + .020) - .030)); return min(d, smin(bone(px, py, pz, -.046, .032, .02, -.075, .032, .02, .0060, .0085), max(r - .008, abs(px + .02) - .038), .002))
# The wings

PX, PY, PZ = .050, 1.265, -.150; SWEEP = .66; RIBS = ((1.18, .690), (.60, .640), (.02, .530), (-.56, .500), (-1.16, .640))
@njit(**inl)
def wing_space(x, y, z):
    """Along the wing, up, and out of its face."""
    s = abs(x) - PX; q = z - PZ; c, k = math.cos(SWEEP), math.sin(SWEEP); return s * c - q * k, y - PY, s * k + q * c
@njit(**inl)
def rib(i): return RIBS[i]
@njit(**fast)
def wing_at(u, v):
    """Which rib, how far to the next, how far out the paper goes."""
    a = math.atan2(v, max(u, -.05) if u > -.05 else u); n = 0; t = 0.0; R = RIBS[0][1]
    if a > RIBS[0][0]: return 0., 0., R, (a - RIBS[0][0])
    for i in range(4):
        if a <= RIBS[i][0] and a >= RIBS[i + 1][0]: t = (RIBS[i][0] - a) / (RIBS[i][0] - RIBS[i + 1][0]); return float(i), t, mix(RIBS[i][1], RIBS[i + 1][1], t) * (1 - .155 * math.sin(math.pi * t) ** .8), -1.0
    return 3., 1., RIBS[4][1], RIBS[4][0] - a
@njit(**inl)
def wing_face(r, i, t):
    """Folded like a fan: each field has a valley, and the wind stands in it."""
    return .030 * (r / .6) ** 1.5 + (.018 * math.sin(math.pi * t) + .0075 * (abs(t * 4 - math.floor(t * 4) - .5) - .25)) * clamp(r / .3, 0, 1)
@njit(**fast)
def paper(x, y, z):
    u, v, w = wing_space(x, y, z); r = math.sqrt(u * u + v * v); i, t, R, out = wing_at(u, v); e = max(r - R + .004 * math.sin(r * 30 + t * 40) * 0, out * max(r, .05)); nick = .016 * max(0, math.sin(t * 37 + i * 5) - .93) * 10; d = smax(abs(w + wing_face(r, i, t)) * .80 - .0030, max(e + nick, .055 - r), .002)
    # Painted tails: two ribbons with paper bows, from the lowest rib.
    return d
@njit(**fast)
def ribs(x, y, z):
    """Split bamboo, with a knot at every node, bound where the ribs meet."""
    u, v, w = wing_space(x, y, z); d = 9.0
    for i in range(5):
        a, l = RIBS[i]; c, s = math.cos(a), math.sin(a); g, h = u * c + v * s, -u * s + v * c; q = w + wing_face(max(g, 0), i, 0.0); k = g * 9 + i * .3; f = abs(k - math.floor(k) - .5) / 9; d = min(d, smax(math.sqrt(h * h + q * q) - mix(.0095, .0055, clamp(g / l, 0, 1)) - .0026 * near(f, .005), max(-.01 - g, g - l - .018), .003))
    d = smin(d, smax(math.sqrt(u * u + v * v) - .034, abs(w) - .013, .005), .004); s = abs(x); d = min(d, smin(bone(s, y, z, 0, PY + .005, -.140, PX + .004, PY, PZ + .004, .016, .015), bone(s, y, z, 0, 1.345, -.128, 0, 1.140, -.126, .0165, .0150), .008)); return d
@njit(**fast)
def fittings(x, y, z):
    """Brass: the joints, a buckle where the belts cross, small bells."""
    u, v, w = wing_space(x, y, z); r = math.sqrt(u * u + v * v); d = smax(abs(r - .030) - .0050, abs(w) - .0165, .003); d = min(d, smax(r - .013, abs(w) - .021, .003))
    for i in range(5): a, l = RIBS[i]; c, s = math.cos(a), math.sin(a); g, h = u * c + v * s, -u * s + v * c; q = w + wing_face(l, i, 0.0); d = min(d, smax(math.sqrt(h * h + q * q) - .0098, abs(g - l) - .018, .003)); d = min(d, ball(g - l - .022, h, q, .0085))
    zz = ahead(TORSO, 0., 1.212) + .0285; q = math.sqrt(x * x + (y - 1.215) ** 2); d = min(d, smax(abs(q - .0245) - .0060, abs(z - zz) - .0055, .003)); d = min(d, smax(q - .010, abs(z - zz) - .0075, .003)); px, py, pz = x + .172, y - .955, z - .030; px, pz = spin(px, pz, .15); d = min(d, smax(math.sqrt(py * py + pz * pz) - .011, abs(px + .020) - .041, .003))
    return d
@njit(**fast)
def thread(x, y, z):
    """String on the reel: the same light."""
    px, py, pz = x + .172, y - .955, z - .030; px, pz = spin(px, pz, .15); r = math.sqrt(py * py + pz * pz); return max(max(r - .041 - .0018 * abs(math.sin(px * 560 + .5 * math.atan2(py, pz))), abs(px + .020) - .0195), .018 - r)
@njit(**fast)
def charms(x, y, z):
    """Slips of paper with a light of their own, on threads from the wings."""
    u, v, w = wing_space(x, y, z); d = 9.0
    for i in range(1, 5):
        a, l = RIBS[i]; tu, tv = l * math.cos(a), l * math.sin(a); h = .030 + .008 * (i % 2); q = w + wing_face(l, i, 0.0); d = min(d, max(math.sqrt((u - tu) ** 2 + q * q) - .0016, abs(v - tv + h * .5 + .006) - h * .5)); py = v - tv + h + .050; d = min(d, smax(abs(q - .004 * math.sin(py * 70)) * .9 - .0024, max(abs(u - tu) - .0165, max(abs(py) - .042, (-.042 - py + .016 - abs(u - tu)) * .7)), .0015))
    return d
