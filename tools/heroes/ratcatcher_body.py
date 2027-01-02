"""The ratcatcher's body: a bent little man in a tailcoat made for somebody else, with a cage on his back that is never quite still."""
from flesh import *
SX, SY, SZ = .165, 1.130, .004; AX, AY = .5736, -.8192; UPPER, WRIST, HAND = .270, .530, .96
TORSO = np.array([[.16, .245, .215, -.030], [.35, .215, .185, -.030], [.55, .170, .145, -.018], [.70, .150, .126, -.008], [.82, .142, .116, -.006], [.95, .156, .128, -.020], [1.05, .168, .140, -.022], [1.13, .156, .132, .002], [1.20, .102, .104, .040], [1.25, .070, .074, .070], [1.30, .060, .062, .095]])
LEG = ((.078, .690, -.008), (.096, .395, .034), (.104, .075, -.012), (.110, .026, .110))
@njit(**fast)
def trunk(x, y, z): return hull(TORSO, x, y, z)
@njit(**inl)
def arm_space(x, y):
    dx, dy = abs(x) - SX, y - SY; return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def sleeve(u, v, w): return smin(bone(u, v, w, .0, -.006, 0, UPPER, 0, -.004, .066, .050), bone(u, v, w, UPPER, 0, -.004, .50, 0, .004, .050, .058), .03)
@njit(**fast)
def under(x, y, z):
    u, v = arm_space(x, y); return smin(smax(trunk(x, y, z), y - 1.20, .06), smax(sleeve(u, v, z - SZ), y - 1.20, .05), .06)

@njit(**inl)
def coat_way(a, y):
    """How far the tails stand off, and their folds."""
    t = clamp((.74 - y) / .56, 0, 1.1); return .016 + .050 * t + (.006 + .036 * t) * (wave(a * 4.2 + .8 * math.sin(a * 2 + .4) + .6 * math.sin(t * 5)) - .5) + .005 * t * math.sin(a * 15 + t * 7)
@njit(**fast)
def coat(x, y, z):
    """Cut away in front, two long ragged tails behind, sleeves that swallow half of his hands."""
    a = math.atan2(x, z + .010); b = abs(a); s = 1.0 if x > 0 else -1.0; o = trunk(x, y, z) - coat_way(a, y); u, v = arm_space(x, y); w = z - SZ; c = math.atan2(w, v)
    t = abs(o) - .0055; o2 = .0060 * (wave((y * 30 + abs(x) * 24 + 1.1 * math.sin(x * 11))) - .5) * step(.78, .86, y) * step(1.1, 1.0, y) * step(.06, .13, abs(x)); t -= o2
    hem = .165 + .035 * math.sin(a * 7 + 1.3) + .020 * math.sin(a * 19) + .010 * math.sin(a * 41) + .16 * max(0.0, 1 - abs(b - 3.14159) / .22)
    # The front edge swings back from the button to the tails.
    open_ = (.30 + .10 * step(.86, 1.12, y) + 1.45 * step(.80, .55, y) ** .8 + .30 * step(.55, .2, y)) - b; t = smax(t, open_ * .15, .006); t = smax(t, hem - y, .005); t = smax(t, y - 1.185, .02)
    t = smax(t, -max(abs(x) - .003 - .12 * max(.66 - y, 0), max(y - .66, z)), .006)
    m = sleeve(u, v, w) - .008; m -= .0080 * (wave(u * 58 + 1.1 * math.sin(c + s * .7)) - .45) * (near(u - UPPER, .06) + .7 * near(u - .42, .05)) + .0075 * (wave(c * 5 + .7) - .45) * near(u - .03, .04); m = smax(m, u - .515, .01)
    # Wide cuffs, turned over and frayed.
    r = math.sqrt(v * v + w * w); k = .0700 + .020 * step(.45, .53, u) + .0030 * math.sin(c * 5); e = .440 + .006 * math.sin(c * 3); m = smin(m, smax(abs(r - k) - .0060, max(e - u, u - .545 - .008 * math.sin(c * 4 + s) - .004 * math.sin(c * 13)), .004), .006); m = smax(m, -max(r - k + .012, .49 - u), .004)
    # A patch on his left elbow.
    if s > 0: q = max(abs(u - .285) - .034, abs(c - 2.6) * .05 - .030); m = smin(m, smax(abs(sleeve(u, v, w) - .0165) - .0040, q, .003), .002)
    d = smin(t, m, .030)
    # Lapels, and a collar that stands up to his ears.
    e0 = .30 + .10 * step(.86, 1.12, y); l = smax(abs(o - .0085 - .004 * step(.0, .02, (b - e0) * .15)) - .0048, max(max(e0 - .02 - b, 0.) * .15 - .0, (b - e0) * .15 - .008 - .034 * step(.80, 1.06, y) + .030 * near(y - 1.075, .012)), .004); l = smax(l, max((e0 - b) * .15, max(.79 - y, y - 1.17)), .003); d = smin(d, max(l, -z), .003)
    px, pz = x, z - .030 - .45 * (y - 1.17); r = math.sqrt((px / 1.06) ** 2 + pz * pz); k = clamp((y - 1.14) / .16, 0, 1); way = .094 + .034 * k * k; h = 1.325 + .020 * math.sin(a * 3) - .11 * step(.45, 1.0, math.cos(a)); q = smax(abs(r - way) - .0060, max(1.13 - y, y - h), .006); q = smin(q, smax(abs(r - way - .010 - .012 * k) - .0050, max(1.20 - y, y - h), .006), .004); q = smax(q, -max(b - .50 - .35 * k, -pz), .008)
    return smin(d, q, .012)
@njit(**fast)
def waistcoat(x, y, z):
    """Striped, buttoned wrongly, and a shirt front that was white once."""
    o = trunk(x, y, z) - .006; a = math.atan2(x, z); d = o - .0045 * (wave(y * 48 + 2 * abs(a)) - .5) * near(y - .84, .06); d = smax(d, y - 1.17 + .11 * step(.50, .0, abs(a)) * step(-.01, .01, z), .006); d = smax(d, .655 + .050 * abs(a) * step(.0, .02, z) - .018 * near(abs(x) - .045, .02) - y, .006); d = smax(d, -max(o + .012, .72 - y), .004)
    d += .0018 * near(x - .012 - .03 * (y - .9), .0016) * step(.0, .02, z); return smin(d, smax(trunk(x, y, z) + .002, max(max(1.0 - y, y - 1.23), .02 - z), .01), .003)
@njit(**fast)
def muffler(x, y, z):
    """Wound twice around his neck, one end over the shoulder in front."""
    px, pz = x, z - .050 - .35 * (y - 1.20); a = math.atan2(x, pz); r = math.sqrt((px / 1.05) ** 2 + pz * pz); d = 9.0
    for i in range(2): h = 1.178 + .036 * i + .016 * math.sin(a + 2.1 * i + .4); k = y - h; q = math.sqrt(((r - .088 + .006 * i) / .022) ** 2 + (k / .026) ** 2); d = smin(d, (q - 1) * .020 - .0040 * (wave(a * 4 + k * 90 + i) - .5), .006)
    # The end that hangs down.
    t = clamp((1.17 - y) / .34, 0, 1); cx = -.050 - .020 * t + .012 * math.sin(t * 7); cz = ahead(TORSO, cx, max(y, .7)) + .034; bx, bz = x - cx, z - cz; w = .036 + .008 * t; e = smax(abs(bz + .25 * abs(bx)) - .0085 - .0030 * math.sin(bx * 260), max(abs(bx) - w, max(.840 + .012 * math.sin(bx * 330) - y, y - 1.19)), .005); return smin(d, e, .010)
@njit(**fast)
def breeches(x, y, z):
    s = abs(x); a = math.atan2(s - .09, z); d = bone(s, y, z, .080, .70, -.008, .096, .44, .028, .088, .066); d = smin(d, egg(s - .100, y - .50, z - .010, .074, .090, .078), .04)
    d -= .0075 * (wave(a * 6 + y * 12) - .5) * near(y - .44, .05) + .006 * (wave(y * 34 + 1.6 * math.sin(a + .8)) - .5) * near(y - .58, .06); d = smin(d, egg(s, y - .735, z + .006, .136, .08, .112), .04); d = smax(d, .400 - y, .008); px, py, pz = s - .096, y - .405, z - .032; return smin(d, smax(abs(math.sqrt(px * px + pz * pz) - .060) - .0065, abs(py) - .012, .004), .004)
@njit(**fast)
def stockings(x, y, z):
    s = abs(x); a = math.atan2(s - .10, z); d = bone(s, y, z, .096, .44, .030, .104, .09, -.012, .050, .034); d = smin(d, egg(s - .100, y - .295, z + .010, .046, .090, .052), .03); d -= .0060 * (wave(y * 62 + 1.3 * math.sin(a + (1 if x > 0 else 0))) - .5) * (near(y - .125, .035) + (.9 if x > 0 else .2) * near(y - .22, .05)); return smax(d, .092 - y, .01)
FX = .106
@njit(**fast)
def boots(x, y, z):
    """Shoes a few sizes too large, with curling toes and a buckle."""
    s = abs(x) - FX; f = 1.16; fx = s - .06 * max(z, 0); curl = .050 * step(.07, .19, z) ** 2; yy = y - curl
    d = egg(fx, yy - .052, z - .050, .0500, .046, .150); d = smin(d, egg(fx, yy - .045, z - .130, .0470, .034, .080), .03); d = smin(d, egg(fx, y - .070, z + .034, .0440, .060, .050), .03); d = smin(d, bone(fx, yy, z, 0, .046, .19, 0, .060, .236, .020, .007), .03)
    d = smax(d, .014 + .026 * step(.055, .02, z) - yy, .004); so = smax(egg(fx, 0, z - .056, .0510, 1, .152), abs(yy - .011 - .026 * step(.07, .02, z)) - .0070, .004); so = min(so, smax(brick(fx, y - .018, z + .040, .036, .018, .032, .010), -y, .003)); d = smin(d, so, .003)
    k = math.sqrt(s * s + (z + .012) ** 2); d = smax(d, -max(k - .037, .088 - y), .004); d = smin(d, smax(abs(k - .050) - .0070, abs(y - .108 - .25 * max(-z - .02, 0)) - .018, .005), .006); return smin(d, smax(egg(fx, yy - .060, z - .045, .044, .056, .050) - .004, max(abs(z - .060 + .4 * (y - .09)) - .030, .07 - y), .004), .004)
@njit(**inl)
def palm_space(x, y, z): u, v = arm_space(x, y); return .565 + (u - WRIST) / HAND, v / (HAND * .84), (z - SZ) / (HAND * .84)
@njit(**fast)
def hands(x, y, z):
    """Long fingers; the gloves have lost theirs."""
    U, V, W = palm_space(x, y, z); r = math.sqrt(V * V + W * W); d = hand(U, V, W, smax(r - .040, abs(U - .52) - .07, .01)); g = .0026 * step(.706, .702, U) * (1 if W < .066 else step(.668, .664, U)); return (d - g - .0016 * (wave(U * 120 + V * 30) - .5) * step(.60, .56, U)) * HAND * .80

# The cage
GX, GY, GZ = .0, .965, -.288; GW, GH, GD = .150, .190, .112
@njit(**inl)
def cage_space(x, y, z): px, py, pz = x - GX, y - GY, z - GZ; py, pz = spin(py, pz, -.10); px, py = spin(px, py, .05); return px, py, pz
@njit(**fast)
def cage(x, y, z):
    """Bent bars between two frames, a roof like a little house, a door with a bolt that has been chewed."""
    px, py, pz = cage_space(x, y, z); d = 9.0; s = abs(px)
    for h in (-GH, -.02, GH): d = min(d, smax(abs(brick(px, py - h, pz, GW, .2, GD, .025)) - .0042, abs(py - h) - .0075, .002))
    for i in range(7):
        bx = (i - 3) * .046; bend = .010 * math.sin(i * 2.3 + 1) * math.cos(py * 8); q = math.sqrt((px - bx - bend) ** 2 + (abs(pz) - GD) ** 2) - .0042; d = min(d, max(q, abs(py) - GH))
    for i in range(5): bz = (i - 2) * .046; q = math.sqrt((pz - bz - .008 * math.sin(i * 3.1) * math.cos(py * 8)) ** 2 + (s - GW) ** 2) - .0042; d = min(d, max(q, abs(py) - GH))
    # Roof: bars that meet at a ring to carry it by.
    for i in range(4):
        for k in (-1, 1): d = min(d, bone(s, py, pz, GW * (i / 3.), GH, k * GD, .010 * (i / 3.), GH + .105, 0, .0042, .0042)) if True else d
    d = min(d, math.sqrt((math.sqrt(px * px + (py - GH - .128) ** 2) - .024) ** 2 + pz * pz) - .0060); d = min(d, ball(px, py - GH - .100, pz, .0125))
    q = smax(abs(max(abs(px + .020) - .058, abs(py - .085) - .070)) - .0045, abs(pz + GD + .006) - .0045, .002); d = min(d, q); d = min(d, bone(px, py, pz, .030, .090, -GD - .010, .068, .090, -GD - .010, .0058, .0058)); d = min(d, smax(brick(px - .050, py - .090, pz + GD + .009, .014, .018, .006, .004), .0 - 1, .002)); return d
@njit(**fast)
def board(x, y, z):
    """Floor and roof edge of old wood, straw that sticks out, and the straps."""
    px, py, pz = cage_space(x, y, z); d = brick(px, py + GH + .010, pz, GW + .014, .011, GD + .014, .004) - .0010 * math.sin(pz * 300 + 4 * math.sin(px * 30)); o = under(x, y, z); s = abs(x); cx = .098 - .020 * step(1.12, .85, y); k = smax(abs(o - .0290) - .0085, abs(s - cx) - .0135, .004); k += .0013 * near(abs(s - cx) - .0092, .0012); d = min(d, smax(k, max(.80 - y, 0.0 if z > -.5 else 1.0), .003))
    return min(d, smax(smax(abs(trunk(x, y, z) - .0225) - .0045, abs(y - .775 + .014 * math.cos(math.atan2(x, z))) - .0170, .003), -9.0, .003))
@njit(**fast)
def straw(x, y, z):
    px, py, pz = cage_space(x, y, z); d = smax(egg(px, py + GH - .010, pz, GW - .008, .030, GD - .008), -GH - py, .004) - .0035 * math.sin(px * 190 + 3 * math.sin(pz * 90)) * math.sin(pz * 210 + py * 100)
    for i in range(13):
        a = i * 2.399; c, s = math.cos(a), math.sin(a); d = min(d, bone(px, py, pz, c * .09, -GH + .016, s * .06, c * (GW + .030 * luck(i, 1, 1)), -GH - .012 + .05 * luck(i, 2, 1), s * (GD + .045 * luck(i, 3, 1)), .0032, .0016))
    return d
@njit(**inl)
def rat(x, y, z, sit):
    """Looks towards +Z from the origin under its chin. `sit` lifts its back."""
    X = abs(x); d = egg(x, y - .010, z + .010, .0200, .0190, .030); d = smin(d, bone(x, y, z, 0, .004, .012, 0, -.002, .040, .0120, .0052), .012); d = smin(d, egg(x, y + .018 - .01 * sit, z + .060, .034, .036 + .010 * sit, .050), .022); d -= .0011 * math.sin(y * 700 + 5 * math.sin(z * 190) + x * 300)
    e = egg(X - .0165, y - .030, z + .008, .0125, .0140, .0045); e = smax(e, -egg(X - .0165, y - .030, z + .003, .0085, .0100, .0040), .002); d = smin(d, e, .004); d = smin(d, egg(X - .016, y + .040, z + .018, .006, .010, .012), .006); return smin(d, ball(x, y + .001, z - .0450, .0040), .002)
RATS = ((-.060, -.110, -.075, 3.5, .2), (.070, -.120, -.050, 2.2, 1.), (.010, -.045, -.072, 3.0, .6), (-.085, -.120, .050, -1.2, .4))
@njit(**inl)
def rat_space(i, px, py, pz): a, b, c, t, k = RATS[i]; qx, qy, qz = px - a, py - b, pz - c; qx, qz = spin(qx, qz, -t); return qx, qy, qz
@njit(**fast)
def rats(x, y, z):
    px, py, pz = cage_space(x, y, z); d = 9.0
    for i in range(4): qx, qy, qz = rat_space(i, px, py, pz); d = min(d, rat(qx, qy, qz, RATS[i][4]))
    d = min(d, smax(egg(px, py + .140, pz, .100, .050, .066), -GH - py, .01))
    # One tail hangs out.
    for a, b, r0, r1 in TAIL: d = min(d, stick(x, y, z, a, b, r0, r1))
    return d
TP = ((-.060, .800, -.395), (-.072, .700, -.445), (-.060, .590, -.452), (-.075, .490, -.430))
TAIL = ((TP[0], TP[1], .0085, .0070), (TP[1], TP[2], .0070, .0052), (TP[2], TP[3], .0052, .0020), ((-.055, .815, -.34), TP[0], .0090, .0085))
@njit(**fast)
def gleam(x, y, z):
    """Their eyes."""
    px, py, pz = cage_space(x, y, z); d = 9.0
    for i in range(4): qx, qy, qz = rat_space(i, px, py, pz); d = min(d, ball(abs(qx) - .0125, qy - .0135, qz - .0125, .0060))
    return d
@njit(**fast)
def brass(x, y, z):
    """Odd buttons, a watch chain, buckles on belt and shoes, and the whistle that no child should hear."""
    d = 9.0
    for i in range(5): h = .745 + .058 * i; cx = .022 + .03 * (h - .9) + .006 * (i % 2); cz = ahead(TORSO, cx, h) + .010; q = math.sqrt((x - cx) ** 2 + (y - h) ** 2); d = min(d, smax(q - .0088 - .002 * (i % 2), abs(z - cz) - .0042, .003))
    for i in range(13): t = i / 12; cx = .030 + .085 * t; h = .865 - .050 * math.sin(t * 3.14); cz = ahead(TORSO, cx, h) + .0125; d = min(d, math.sqrt((math.sqrt((x - cx) ** 2 + (y - h) ** 2) - .0052) ** 2 + (z - cz) ** 2) - .0019)
    zz = ahead(TORSO, 0, .765) + .028; d = min(d, max(brick(x, y - .763, z - zz, .026, .022, .0050, .004), -brick(x, y - .763, z - zz, .018, .0140, .03, .002)))
    s = abs(x) - FX; yy = y - .102 + .55 * (z - .070); d = min(d, max(brick(s - .05 * z, y - .096 - .0, z - .082 - .0, .021, .016, .0062, .003), -brick(s - .05 * z, y - .096, z - .082, .0145, .0095, .03, .002)))
    # The whistle, on a cord around his neck; and three traps on his belt.
    d = min(d, smin(bone(x, y, z, .066, 1.005, .158, .058, .925, .160, .0120, .0105), ball(x - .066, y - 1.022, z - .155, .0090), .004)); d = max(d, -ball(x - .061, y - .965, z - .174, .0060)); return d
@njit(**fast)
def iron(x, y, z):
    """Traps on his belt, and a bunch of keys."""
    d = 9.0
    for i in range(3):
        a = 1.25 + .42 * i; r = .172 + .01 * i; cx, cz = r * math.sin(a) , r * .84 * math.cos(a) - .006; h = .650 - .030 * (i % 2); px, pz = x + cx, z - cz; px, pz = spin(px, pz, a); py = y - h; px, py = spin(px, py, .12 * (i - 1)); q = math.sqrt(px * px + py * py); t = math.atan2(py, px)
        d = min(d, smax(abs(q - .042) - .0042, abs(pz) - .0052 - .0035 * abs(math.sin(t * 9)), .002)); d = min(d, smax(abs(px) - .0080, max(abs(py) - .042, abs(pz) - .0030), .002)); d = min(d, smax(q - .0135, abs(pz - .003) - .0030, .002)); d = min(d, bone(px, py, pz, 0, .042, 0, 0, .115, -.012, .0036, .0036))
    px, py, pz = x - .168, y - .690, z - .040; d = min(d, math.sqrt((math.sqrt(py * py + pz * pz) - .022) ** 2 + px * px) - .0030)
    for i in range(4): t = (i - 1.5) * .34; qy, qz = spin(py + .020, pz, t); d = min(d, min(bone(px - .004 * (i % 2), qy, qz, 0, -.004, 0, 0, -.068 - .008 * (i % 2), 0, .0036, .0036), smax(brick(px - .004 * (i % 2), qy + .062, qz - .008, .0022, .0080, .0075, .001), -9., .001))); d = min(d, math.sqrt((math.sqrt(qy * qy + qz * qz) - .0085) ** 2 + (px - .004 * (i % 2)) ** 2) - .0026)
    return d
