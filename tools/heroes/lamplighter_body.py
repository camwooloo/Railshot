"""The lamplighter's body: storm coat with two shoulder capes, gauntlets, boots, and a street lamp carried on the back."""
from clay import *
from clay import fast, inl
SX, SY, SZ = .232, 1.495, -.025        # shoulder joint
AX, AY = .5736, -.8192                 # the way the arm hangs at rest
UPPER, LOWER = .295, .285              # lengths of the arm

#  height: half width, half depth, middle
TORSO = np.array([[.50, .318, .262, -.030], [.66, .290, .236, -.028], [.84, .245, .198, -.018], [1.00, .208, .168, -.010], [1.10, .192, .156, -.006], [1.20, .206, .168, -.004], [1.33, .242, .186, -.006],
                  [1.44, .246, .178, -.016], [1.52, .196, .142, -.028], [1.57, .130, .108, -.034], [1.61, .098, .094, -.030]])

@njit(**fast)
def trunk(x, y, z):
    w, d, c = table(TORSO, 1, y), table(TORSO, 2, y), table(TORSO, 3, y)
    q = math.sqrt((x / w) ** 2 + ((z - c) / d) ** 2)
    return (q - 1) * (w * d) / math.sqrt((w * (z - c) / max(q, 1e-4) / d) ** 2 + (d * x / max(q, 1e-4) / w) ** 2 + 1e-9) * .96 if q > .2 else -min(w, d) * .8
@njit(**inl)
def arm_space(x, y):
    """Along the arm, and out towards the back of the hand."""
    dx, dy = abs(x) - SX, y - SY
    return dx * AX + dy * AY, -dx * AY + dy * AX
@njit(**fast)
def sleeve(x, y, z):
    u, v = arm_space(x, y); w = z - SZ
    b = bone(u, v, w, -.02, -.004, 0, UPPER, 0, -.004, .092, .074)
    return smin(b, bone(u, v, w, UPPER, 0, -.004, .50, 0, .006, .074, .066), .03)

@njit(**fast)
def under(x, y, z):
    """Chest and sleeves as one, without folds, for everything that lies on them."""
    return smin(smax(trunk(x, y, z), y - 1.540, .08), smax(sleeve(x, y, z), y - 1.545, .07), .10)

@njit(**fast)
def coat(x, y, z):
    side = 1.0 if x > 0 else -1.0
    a = math.atan2(x, z + .02)
    # Skirts of the coat: heavy folds that open towards the hem.
    low = step(1.06, .62, y)
    t = trunk(x, y, z) - low * (.030 * (wave(a * 4.5 + .5 * math.sin(a * 2 + 1) + .6 * math.sin(y * 7)) - .55) + .010 * math.sin(a * 13 + y * 9))
    # Cloth gathers below the belt and pulls across the chest.
    t -= .007 * (wave(a * 14 + 1.5 * math.sin(a * 3)) - .5) * near(y - 1.03, .045)
    t -= .006 * (wave(a * 12 + .7) - .5) * near(y - 1.165, .035)
    t -= .007 * wave((y - 1.25) * 34 + abs(x) * 20 + 1.2 * math.sin(x * 9)) * step(1.16, 1.24, y) * step(1.40, 1.30, y) * step(.06, .15, abs(x))
    # The right side closes over the left.
    f = x + .050 - .05 * (y - 1.1)
    lap = .0085 * step(-.002, .002, f) * step(.02, .06, z) * step(.95, 1.02, y) * step(.3, .2, abs(x))
    t -= lap
    # Open below: a wedge in front, a slit behind.
    wedge = (abs(x + .030) - .004 - .16 * max(1.00 - y, 0.0)) if z > -.02 else (abs(x) - .004 - .10 * max(.90 - y, 0.0))
    t = smax(t, -max(wedge, y - (1.02 if z > -.02 else .92)), .014)
    hem = .575 + .016 * math.sin(a * 3 + .5) + .012 * math.sin(a * 7)
    t = smax(t, hem - y, .006)
    t = smax(t, y - 1.60, .01)
    hollow = trunk(x, y, z) + .011 - low * (.030 * (wave(a * 4.5 + .5 * math.sin(a * 2 + 1) + .6 * math.sin(y * 7)) - .55) + .010 * math.sin(a * 13 + y * 9))
    t = smax(t, -max(hollow, y - .99), .004)
    # Sleeves: folds ring the elbow and pile up above the glove.
    u, v = arm_space(x, y); w = z - SZ; b = math.atan2(w, v)
    s = sleeve(x, y, z)
    s -= .011 * (wave(u * 46 + 1.1 * math.sin(b + side * .6) + .8 * math.sin(b * 2)) - .45) * (near(u - UPPER, .07) + .8 * near(u - .43, .06))
    s -= .006 * (wave(u * 30 + 2.2 * math.sin(b)) - .5) * near(u - .17, .08)
    s = smax(s, u - .50, .01)
    return smin(t, s, .035)

@njit(**fast)
def capes(x, y, z):
    """Two short capes, one over the other, that stand off the shoulders."""
    a = math.atan2(x, (z + .03) * 1.25)
    d = 9.0
    for k in (0, 1):
        edge = (1.235 if k == 0 else 1.365) + .020 * math.cos(a) ** 2 + .010 * math.sin(a * 5 + k) - .030 * abs(math.sin(a))
        top = 1.56
        t = clamp((top - y) / (top - edge), 0, 1.2)
        out = .016 + .016 * k + .030 * t * t
        f = .034 * t * (wave(a * (6.5 if k == 0 else 5.0) + .8 * math.sin(a * 2 + k) + k * 1.3) - .55) + .007 * t * math.sin(a * 21 + y * 14)
        q = under(x, y, z) - out - f
        q = smax(abs(q) - .0055, edge - y, .005)
        # Turned edge.
        # Open in front, each side a little apart.
        q = smax(q, -max(abs(x) - .050 - (.085 if k == 0 else .095) * t ** 1.2, -z), .008)
        # Up to the collar.
        q = smax(q, .092 - math.sqrt(x * x + (z + .028) ** 2), .006)
        d = min(d, q)
    return d

@njit(**fast)
def collar(x, y, z):
    """Turned up and folded over, open in front."""
    a = math.atan2(x, z + .020); t = clamp((y - 1.535) / .12, 0, 1)
    r = math.sqrt((x / 1.04) ** 2 + (z + .024) ** 2)
    way = .104 + .012 * t + .006 * math.cos(a * 2)
    d = abs(r - way) - .0065
    top = 1.655 - .060 * step(.3, 1.0, math.cos(a)) + .012 * abs(math.sin(a * 2))
    d = smax(d, y - top, .006)
    # The part that lies folded outside.
    o = abs(r - way - .018 - .030 * (1 - t)) - .0062
    o = smax(smax(o, y - top - .001, .008), 1.560 - .034 * step(.2, .8, math.cos(a)) * step(.35, .8, abs(a)) - y, .005)
    d = smin(d, o, .010)
    d = smax(d, 1.525 - y, .01)
    return smax(d, -max(abs(a) - .42 - .35 * t, -z), .010)

@njit(**fast)
def scarf(x, y, z):
    """Thick wool, wound twice, one end over the chest."""
    d = 9.0
    for k in (0, 1, 2):
        a = math.atan2(x, z + .020)
        r = math.sqrt(x * x + (z + .018) ** 2)
        h = 1.562 + .027 * k + .016 * math.cos(a + k * 2.1) - .020 * step(.0, 1, math.cos(a)) * (2 - k)
        R = .088 + .012 * step(0, 1, math.cos(a)) * (1.5 - .5 * k)
        q, v = r - R, y - h
        g = .0035 * math.cos(7 * math.atan2(v, q) + a * 5 + k)
        d = smin(d, math.sqrt((q / .95) ** 2 + (v / 1.05) ** 2) - .0265 - g, .004)
    # The end hangs over the capes and is frayed below.
    y0, y1 = 1.56, 1.225
    t = clamp((y0 - y) / (y0 - y1), 0, 1); cx = .030 + .030 * t + .012 * math.sin(t * 5)
    w, dd, c = table(TORSO, 1, y), table(TORSO, 2, y), table(TORSO, 3, y)
    zz = c + dd * math.sqrt(max(1 - (x / w) ** 2, .05)) + .036 + .030 * t * t - .012 * step(.25, 0, t)
    fold = .0060 * math.cos((x - cx) * 150 + 2 * math.sin(t * 4))
    e = brick(x - cx, y - (y0 + y1) / 2, z - zz - fold, .044 + .014 * t, (y0 - y1) / 2, .0095, .008)
    d = smin(d, e * .8, .010)
    return d

@njit(**fast)
def belt(x, y, z):
    """Everything of leather around the body: the belt, pouches and the straps of the lamp."""
    b = trunk(x, y, z)
    d = smax(abs(b - .016) - .0065, abs(y - 1.085 + .008 * math.cos(math.atan2(x, z))) - .030, .005)
    d += .0016 * near(abs(y - 1.085 + .008 * math.cos(math.atan2(x, z))) - .0235, .0016)
    # Pouches at both hips.
    for s, yy, w, h, a in ((1, 1.005, .046, .058, 1.05), (-1, 1.015, .036, .046, -.85), (-1, 1.000, .040, .060, -1.65)):
        q = table(TORSO, 1, yy); e = table(TORSO, 2, yy)
        px, pz = x - (q + .034) * math.sin(a), z + .01 - (e + .034) * math.cos(a)
        px, pz = spin(px, pz, -a * 1.02)
        p = brick(px, y - yy, pz, w, h, .030 - .0 * h, .014)
        # Its lid, with a tongue.
        l = brick(px, y - yy - h * .52, pz - .004, w + .005, h * .52, .031, .012)
        l = smin(l, brick(px, y - yy + h * .10, pz - .030, .012, h * .32, .008, .006), .004)
        p = smin(p, l, .003)
        d = min(d, p)
    return d

@njit(**fast)
def straps(x, y, z):
    """The harness of the lamp, over the capes."""
    cx = .172 - .085 * step(1.52, 1.14, y)
    o = under(x, y, z)
    e = clamp((1.56 - y) / .2, 0, 1.2)
    off = mix(.050, .068, e) if z > -.03 else .052
    off = mix(off, .024, step(1.25, 1.13, y))
    d = smax(abs(o - off) - .0060, abs(abs(x) - cx) - .021, .004)
    d += .0014 * near(abs(abs(x) - cx) - .0155, .0014)
    d = smax(d, 1.085 - y, .004)
    # Across the chest, between both.
    c = smax(smax(abs(o - off - .002) - .0055, abs(y - 1.315) - .016, .004), abs(x) - cx, .004)
    return min(d, max(c, -z))

# Hands

@njit(**fast)
def hand(u, v, w, d):
    """A gloved hand with its fingers a little bent, joined to what is around the wrist."""
    palm = brick(u - .628, v + .002, w - .002, .060, .0275, .056, .024)
    palm = smin(palm, egg(u - .600, v + .016, w - .034, .040, .024, .030), .02)
    d = smin(d, palm, .030)
    for k in range(4):
        zz = .0435 - k * .0285; long = (.094, .103, .097, .078)[k]; rr = .0168 - .0010 * (k == 3)
        sp = (.16, .04, -.06, -.17)[k]; bend = .20 + .07 * k
        ax, ay, az = .676 - .006 * abs(k - 1), .002, zz
        bx, by, bz = ax + long * .44, ay - long * .10 - .05 * bend * .1, az + sp * long * .44
        cx, cy, cz = bx + long * .32 * math.cos(bend), by - long * .32 * math.sin(bend) - .004, bz + sp * long * .25
        ex, ey, ez = cx + long * .24 * math.cos(bend * 2.2), cy - long * .24 * math.sin(bend * 2.2), cz + sp * long * .1
        f = bone(u, v, w, ax, ay, az, bx, by, bz, rr * 1.06, rr)
        f = smin(f, bone(u, v, w, bx, by, bz, cx, cy, cz, rr, rr * .92), .006)
        f = smin(f, bone(u, v, w, cx, cy, cz, ex, ey, ez, rr * .94, rr * .84), .006)
        # Seams of the glove at each joint.
        f += .0016 * near(u - bx, .0022) + .0016 * near(u - cx, .0020)
        f -= .0020 * near(u - bx + .010, .007) * step(0, .01, v - by)
        d = smin(d, f, .007)
    t = bone(u, v, w, .592, -.012, .036, .640, -.022, .074, .0235, .0195)
    t = smin(t, bone(u, v, w, .640, -.022, .074, .680, -.030, .084, .0190, .0172), .008)
    t = smin(t, bone(u, v, w, .680, -.030, .084, .706, -.035, .082, .0172, .0140), .006)
    return smin(d, t, .014)

@njit(**fast)
def glove(x, y, z):
    u, v = arm_space(x, y); w = z - SZ
    big = mix(1.0, 1.10, step(.50, .58, u)); u, v, w = .56 + (u - .56) / big, v / big, w / big
    b = math.atan2(w, v)
    # A wide cuff that stands off the sleeve.
    r = math.sqrt((v / .94) ** 2 + (w / 1.04) ** 2)
    R = .060 + .040 * step(.53, .385, u) + .003 * math.sin(b * 5) * step(.50, .40, u)
    c = smax(abs(r - R) - .0055, max(.385 + .012 * math.cos(b) - u, u - .56), .005)
    c = smin(c, smax(abs(r - R - .003) - .0070, abs(u - .397 - .012 * math.cos(b)) - .011, .004), .003)
    wrist = smax(r - .056, abs(u - .550) - .035, .01)
    # Wrinkles at the wrist.
    wrist -= .0035 * (wave(u * 95 + math.sin(b * 2)) - .5)
    return hand(u, v, w, smin(c, wrist, .010))

@njit(**fast)
def trousers(x, y, z):
    s = abs(x); a = math.atan2(s - .112, z)
    d = bone(s, y, z, .100, .97, -.005, .114, .52, .004, .100, .077)
    d = smin(d, bone(s, y, z, .114, .52, .004, .122, .27, -.012, .077, .064), .03)
    d -= .010 * (wave(y * 36 + 1.6 * abs(math.sin(a * .5)) + 1.2 * math.sin(a * 2 + y * 9)) - .5) * (near(y - .50, .06) * step(-.3, .6, -math.cos(a + .4)) + 1.1 * near(y - .345, .045))
    d -= .003 * (wave(y * 21 - 2.4 * abs(math.sin(a * .5 + .6)) + 2) - .5) * near(y - .60, .09) * step(-.2, .7, math.cos(a))
    d -= .005 * (wave(y * 17 + 2 * math.sin(a + 1)) - .5) * near(y - .72, .10)
    d = smin(d, egg(s, y - .98, z + .008, .165, .10, .135), .05)
    return smax(d, .24 - y, .01)

FX = .124
@njit(**fast)
def boots(x, y, z):
    s = abs(x) - FX
    fx = s - .10 * max(z, 0) * .6
    a = math.atan2(s, z + .012)
    shaft = bone(s, y, z, -.004, .315, -.014, 0, .12, -.020, .078, .062)
    shaft = smax(shaft, y - .335 - .020 * math.cos(a), .006)
    shaft -= .0060 * (wave(y * 48 + 1.1 * math.cos(a)) - .5) * near(y - .165, .045)
    # A broad rolled edge above.
    lip = y - .322 - .020 * math.cos(a)
    shaft = smin(shaft, math.sqrt((math.sqrt((s + .004) ** 2 + (z + .014) ** 2) - .078) ** 2 + lip * lip) - .0115, .005)
    foot = egg(fx, y - .064, z - .050, .063, .058, .135)
    foot = smin(foot, egg(fx, y - .058, z - .120, .062, .050, .078), .03)
    foot = smin(foot, egg(fx, y - .070, z + .040, .052, .066, .058), .03)
    d = smin(shaft, foot, .035)
    d = smax(d, .030 - y, .006)
    # A thick sole with a heel.
    sole = smax(egg(fx, 0, z - .052, .070, 1, .158), abs(y - .020) - .018, .005)
    sole = smax(sole, -smax(abs(z - .005) - .024, y - .012, .004), .004)
    d = smin(d, sole, .003)
    # Two straps across.
    for h, zz in ((.118, .055), (.205, .0)):
        q = abs((y - h) + (z - zz) * (.55 if h < .15 else 0)) - .0125
        d = min(d, smax(smin(shaft, foot, .035) - .0065, q, .004))
    return smax(d, -max(bone(s, y, z, -.004, .40, -.014, 0, .22, -.016, .066, .056), .2 - y), .004)

# Metal

LX, LY, LZ = .335, 1.905, -.060        # middle of the lantern
TX, TY, TZ = .0, 1.315, -.325          # middle of the tank

@njit(**fast)
def iron(x, y, z):
    """The post of the lamp on his back, with its cross bar and scrolls, and the frame of the lantern."""
    # Post from the tank upwards and over his left shoulder, like a swan's neck.
    d = bone(x, y, z, .070, 1.10, -.345, .082, 1.78, -.335, .0150, .0125)
    for i in range(9):
        a0, a1 = math.pi * (1 - i / 9), math.pi * (1 - (i + 1) / 9)
        r = .1265
        ax, ay, bx, by = .2085 + r * math.cos(a0), 1.995 + .125 * math.sin(a0), .2085 + r * math.cos(a1), 1.995 + .125 * math.sin(a1)
        az, bz = mix(-.333, LZ, step(0, 1, i / 9)), mix(-.333, LZ, step(0, 1, (i + 1) / 9))
        d = min(d, bone(x, y, z, ax, ay, az, bx, by, bz, .0125, .0125))
    d = smin(d, bone(x, y, z, .082, 1.78, -.335, .082, 1.995, -.333, .0125, .0125), .004)
    for h in (1.50, 1.62, 1.80, 1.96): d = smin(d, egg(x - .077, y - h, z + .336, .0235, .0105, .0235), .004)
    # Cross bar for the ladder.
    d = smin(d, bone(x, y, z, -.045, 1.735, -.335, .205, 1.735, -.335, .0085, .0085), .005)
    for s in (-.045, .205): d = smin(d, ball(x - s, y - 1.735, z + .335, .0165), .004)
    # Scrolls below the neck.
    for k in (0, 1):
        cx, cy = (.140, 1.965) if k == 0 else (.128, 1.850)
        qx, qy = x - cx, y - cy; qz = z + .318 - (.055 if k == 0 else 0)
        a = math.atan2(qy, qx); r = math.sqrt(qx * qx + qy * qy)
        for n in (0, 1, 2):
            w = a + math.pi + n * 2 * math.pi
            R = .0065 + .0052 * w / 1.9
            if R < .044: d = smin(d, math.sqrt((r - R) ** 2 + qz * qz) - .0058, .003)
    # Lantern: four sides, wider above.
    px, py, pz = x - LX, y - LY, z - LZ
    px, pz = spin(px, pz, .5)
    t = clamp((py + .105) / .20, 0, 1); w = mix(.046, .074, t)
    ax, az = abs(px), abs(pz)
    bar = max(math.sqrt((ax - w) ** 2 + (az - w) ** 2) - .0085, abs(py + .005) - .102)
    edge = max(max(ax, az) - w - .010, -(max(ax, az) - w + .010))
    frame = min(max(edge, abs(py - .095) - .010), max(edge, abs(py + .105) - .009))
    mid = max(max(max(ax, az) - w - .004, -(max(ax, az) - w + .005)), abs(py - .045) - .0035)
    l = smin(min(bar, frame), mid, .004)
    # Roof: two steps, a chimney and a ball.
    k = clamp((py - .105) / .055, 0, 1)
    roof = smax(max(ax, az) - mix(.094, .030, k ** .8), abs(py - .132) - .028, .004) * .8
    l = min(l, roof)
    l = min(l, can(px, py - .172, pz, .027, .016, .004)); l = min(l, can(px, py - .190, pz, .036, .005, .003)); l = smin(l, ball(px, py - .207, pz, .0135), .006)
    for s in (-1, 1):
        for e in (-1, 1): l = smin(l, bone(px, py, pz, s * .084, .112, e * .084, s * .100, .134, e * .100, .0075, .0035), .004)
    # Foot and burner.
    l = min(l, smax(max(ax, az) - mix(.052, .018, clamp(-(py + .112) / .04, 0, 1)), abs(py + .130) - .020, .004) * .85)
    l = smin(l, ball(px, py + .158, pz, .012), .005)
    l = min(l, can(px, py + .092, pz, .015, .018, .003))
    d = min(d, l)
    return min(d, bone(x, y, z, LX, 2.115, LZ, LX, 2.00, LZ, .006, .006))

@njit(**fast)
def tank(x, y, z):
    """The gas tank with its valve, gauge and pipes."""
    px, py, pz = x - TX + .035, y - TY, z - TZ
    # Tank with domed ends and hoops.
    d = smin(can(px, py, pz, .083, .120, .03), egg(px, abs(py) - .100, pz, .080, .066, .080), .012)
    for h in (-.085, .0, .085): d = smin(d, smax(math.sqrt(px * px + pz * pz) - .0895, abs(py - h) - .010, .004), .003)
    for i in range(12):
        a = i * math.pi / 6
        d = smin(d, ball(px - .090 * math.sin(a), abs(py) - .085, pz - .090 * math.cos(a), .0048), .002)
    # Valve wheel on top, gauge at the side.
    d = min(d, can(px, py - .180, pz, .013, .030, .003)); d = min(d, ring(px, py - .205, pz, .034, .0062))
    d = min(d, min(bone(px, py, pz, -.034, .205, 0, .034, .205, 0, .0045, .0045), bone(px, py, pz, 0, .205, -.034, 0, .205, .034, .0045, .0045)))
    gx, gy, gz = px + .092, py - .045, pz + .030
    gx, gz = spin(gx, gz, -.5)
    d = min(d, can(gy, gx, gz, .032, .012, .005)); d = smax(d, -can(gy, gx + .013, gz, .0255, .005, .001), .002)
    # Pipe from the tank to the post.
    d = min(d, bone(x, y, z, .030, 1.44, -.330, .072, 1.475, -.336, .0095, .0095)); d = min(d, bone(x, y, z, .030, 1.19, -.335, .072, 1.16, -.344, .0115, .0115))
    return d

@njit(**fast)
def brass(x, y, z):
    """Buckles, buttons, plates on gloves and boots."""
    d = 9.0
    # Belt buckle: a square frame with a flame.
    bz = z - table(TORSO, 2, 1.085) - .016
    b = max(brick(x + .004, y - 1.078, bz - .004, .046, .040, .0085, .005), -brick(x + .004, y - 1.078, bz, .033, .027, .03, .004))
    b = min(b, smin(egg(x + .004, y - 1.070, bz - .004, .0125, .0165, .007), bone(x, y, bz, -.004, 1.080, .004, .002, 1.1000, .005, .0075, .0018), .006))
    d = min(d, b)
    # Two rows of buttons.
    for i in range(3):
        h = 1.155 + .068 * i
        for s in (-.110 - .004 * i, .012 + .004 * i):
            w, e, c = table(TORSO, 1, h), table(TORSO, 2, h), table(TORSO, 3, h)
            zz = c + e * math.sqrt(1 - (s / w) ** 2) + .012
            q = egg(x - s, y - h, z - zz, .0155, .0155, .0075)
            d = min(d, smin(q, ring(x - s, z - zz - .001, y - h, .0125, .0028), .001))
    # Clasp of the capes: two plates and a chain.
    for s in (-1, 1): 
        q = egg(x - s * .058, y - 1.520, z - .130, .021, .021, .009)
        d = min(d, smax(q, -egg(x - s * .058, y - 1.520, z - .141, .011, .011, .006), .003))
    for i in range(7):
        t = (i + .5) / 7; cx = mix(-.045, .045, t); cy = 1.506 - .028 * math.sin(t * math.pi); cz = .136 + .008 * math.sin(t * math.pi)
        d = min(d, math.sqrt((math.sqrt(((x - cx) / 1.3) ** 2 + ((y - cy) if i % 2 else (z - cz)) ** 2) - .0062) ** 2 + ((z - cz) if i % 2 else (y - cy)) ** 2) - .0021)
    # Plates on the back of the gloves, with four knuckles.
    u, v = arm_space(x, y); w = z - SZ
    u, v, w = .56 + (u - .56) / 1.1, v / 1.1, w / 1.1
    p = brick(u - .626, v - .0265 + 3.0 * w * w, w - .002, .040, .0055, .046, .005)
    for k in range(4): p = smin(p, egg(u - .664 + .004 * abs(k - 1), v - .0150, w - .0435 + k * .0285, .0160, .0125, .0128), .004)
    p = smin(p, egg(u - .618, v - .0300, w - .002, .012, .006, .012), .002)
    d = min(d, p)
    # Toe caps, buckles of the straps.
    s = abs(x) - FX; fx = s - .06 * max(z, 0)
    t = smin(egg(fx, y - .064, z - .050, .063, .058, .135), egg(fx, y - .058, z - .120, .062, .050, .078), .03) - .0045
    t = smax(smax(t, .135 - z + .25 * abs(fx), .003), .034 - y, .003)
    for k in range(5): t = smin(t, ball(fx - (k - 2) * .020, y - (.106 - .006 * (k - 2) ** 2), z - .146 + .0 * k, .0042), .002)
    d = min(d, t)
    d = min(d, max(brick(s - .068, y - .205, z + .010, .008, .0185, .0165, .004), -brick(s - .068, y - .205, z + .010, .03, .0115, .0095, .002)))
    # Buckles of the harness.
    yy = 1.385; c = .172 - .085 * step(1.52, 1.14, 1.385); w2, e2, m2 = table(TORSO, 1, yy), table(TORSO, 2, yy), table(TORSO, 3, yy)
    zz = m2 + e2 * math.sqrt(1 - (c / w2) ** 2) + .066
    hx, hy, hz = abs(x) - c, y - yy, z - zz
    hx, hz = spin(hx, hz, -.35)
    d = min(d, max(brick(hx, hy, hz, .027, .019, .006, .004), -brick(hx, hy, hz, .0195, .0115, .03, .002)))
    return d

@njit(**fast)
def flame(x, y, z):
    px, py, pz = x - LX, y - LY + .020, z - LZ
    t = clamp((py + .045) / .125, 0, 1); px += .010 * math.sin(t * 5.5) * t; pz += .008 * math.cos(t * 6) * t
    a = math.atan2(px, pz); g = .10 * math.cos(a * 3 + t * 7) * step(.1, .5, t)
    d = smin(egg(px, py + .018, pz, .027, .030, .027), bone(px, py, pz, 0, -.005, 0, 0, .078, 0, .0225, .0012), .02)
    d = smin(d, bone(px, py, pz, .012, -.010, .006, .022, .036, .004, .011, .0010), .010)
    return d * .8 - g * .010 * step(.9, .4, t)
