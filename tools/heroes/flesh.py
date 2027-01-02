"""What several heroes are made of: bodies from a table, faces from a list of measures, hands, boots, and the bones with who follows them."""
from wear import *
from clay import fast, inl
from lamplighter_body import hand

@njit(**fast)
def hull(T, x, y, z):
    """Distance to a body given as rows of height, half width, half depth and middle."""
    w, d, c = table(T, 1, y), table(T, 2, y), table(T, 3, y); q = math.sqrt((x / w) ** 2 + ((z - c) / d) ** 2)
    return (q - 1) * (w * d) / math.sqrt((w * (z - c) / max(q, 1e-4) / d) ** 2 + (d * x / max(q, 1e-4) / w) ** 2 + 1e-9) * .96 if q > .2 else -min(w, d) * .8
@njit(**fast)
def ahead(T, x, y):
    """Where the front of such a body is."""
    w, d, c = table(T, 1, y), table(T, 2, y), table(T, 3, y); return c + d * math.sqrt(max(1 - (x / w) ** 2, .05))

# The measures of a face, in metres from the middle of the head.
WIDE, TALL, DEEP, JAW, CORNER, CORNER_Y, CHIN_Y, CHIN, CHIN_Z, CHEEK_X, CHEEK, BROW, BROW_Y, EYE_X, EYE_R, OPEN, TILT, TIP_Y, TIP_Z, BUMP, NOSE, MOUTH_Y, MOUTH, LIP, EAR, AGE, HOLLOW = range(27)
def measures(**k):
    o = dict(WIDE=.080, TALL=.102, DEEP=.104, JAW=.058, CORNER=.048, CORNER_Y=-.055, CHIN_Y=-.106, CHIN=.016, CHIN_Z=.064, CHEEK_X=.047, CHEEK=.020, BROW=.008, BROW_Y=.029, EYE_X=.033, EYE_R=.0200, OPEN=.0075, TILT=.10, TIP_Y=-.032,
             TIP_Z=.104, BUMP=.0, NOSE=.010, MOUTH_Y=-.068, MOUTH=.027, LIP=.0075, EAR=1., AGE=.5, HOLLOW=.5); assert set(k) <= set(o), k; o.update(k); return np.array(list(o.values()))

@njit(**fast)
def face(M, x, y, z):
    """x counts from the middle to both sides."""
    d = egg(x, y - .038, z + .017, M[WIDE], M[TALL], M[DEEP]); J = M[JAW]
    d = smin(d, egg(x, y + .050, z - .018, J, .064, .068), .048)
    d = smin(d, bone(x, y, z, M[CORNER], M[CORNER_Y], .004, M[CHIN] * .8, M[CHIN_Y] + .004, M[CHIN_Z] - .006, .016, .0145), .034)
    d = smin(d, egg(x, y - M[CHIN_Y], z - M[CHIN_Z], M[CHIN] * 1.25, M[CHIN], M[CHIN]), .022)
    d = smin(d, egg(x - M[CHEEK_X], y + .016, z - .055, M[CHEEK] * 1.1, M[CHEEK] * .8, M[CHEEK] * 1.1), .032)
    d = smax(d, -egg(x - J - .014, y + .054, z - .050, .005 + .016 * M[HOLLOW], .030, .033), .036)
    d = smax(d, -egg(x - M[WIDE] - .018, y - .039, z - .045, .021, .033, .029), .030)
    d = smin(d, bone(x, y, z, .011, M[BROW_Y] - .002, .088, M[EYE_X] + .025, M[BROW_Y] + .004, .063, M[BROW], M[BROW] * .85), .018)
    ex = M[EYE_X]; r = M[EYE_R]; ez = .0845 - r
    d = smax(d, -egg(x - ex, y - .0036, z - .0925, .0245, .0140, .0210), .012)
    lift = (x - ex) * M[TILT]; e = ball(x - ex, y - .0020, z - ez, r + .0022); q = y - .0020 - lift
    lid = smax(e, -max(max(abs(x - ex) - .0225, abs(q + .0008) - M[OPEN] * math.sqrt(max(1 - ((x - ex) / .0235) ** 2, 0.))), .050 - z), .0025)
    d = smin(d, lid, .0080)
    d += .0016 * near(q - M[OPEN] - .0080, .0018) * step(.022, .016, abs(x - ex)) * step(.055, .07, z)
    d += M[AGE] * .0030 * near(y + .023 - (x - ex) * .26, .0022) * step(.022, .016, abs(x - ex)) * step(.05, .07, z)
    # Nose.
    w = M[NOSE]; ty, tz = M[TIP_Y], M[TIP_Z]
    n = bone(x, y, z, 0, .022, .0800, 0, -.008, .0935 + M[BUMP], w * .78, w * .90); n = smin(n, bone(x, y, z, 0, -.008, .0935 + M[BUMP], 0, ty + .004, tz - .003, w * .90, w * 1.05), .011)
    n = smin(n, egg(x, y - ty, z - tz, w * 1.14, w * 1.0, w * 1.0), .009); n = smin(n, egg(x - w * 1.25, y - ty + .003, z - tz + .016, w * .80, w * .84, w * 1.2), .008)
    n = smax(n, -egg(x - w * .80, y - ty + .0115, z - tz + .009, w * .42, w * .5, w * .66), .004); d = smin(d, n, .013)
    d += (.0008 + .0036 * M[AGE]) * near(x - (.0245 + (-.040 - y) * .52), .0042) * step(-.036, -.046, y) * step(M[MOUTH_Y] - .022, M[MOUTH_Y] - .004, y) * step(.03, .06, z)
    # Mouth.
    l, b = M[LIP], M[MOUTH]; my = y - M[MOUTH_Y]; d = smin(d, egg(x, my, z - .0710, b * 1.12, .024, .020), .018)
    up = smin(egg(x - b * .26, my - l * .72, z - .0865, b * .48, l * .86, .0088), egg(x - b * .64, my - l * .36, z - .0805, b * .42, l * .60, .0074), .006); d = smin(d, up, .0045); d = smin(d, egg(x, my + l * .86, z - .0855, b * .70, l * 1.15, .0100), .0050)
    d += .0036 * near(my + .0008 * math.cos(x * 180), .0016) * step(b * 1.02, b * .74, x) * step(.06, .075, z); d += .0024 * near(my + l * 2.5, .0048) * step(.024, .012, x) * step(.05, .07, z)
    # Lines beside the eyes and on the forehead.
    for i in range(3): a = (i - 1) * .31; d += M[AGE] * .0014 * near((y - .0045) * math.cos(a) - (x - ex - .025) * math.sin(a), .0013) * step(ex + .023, ex + .029, x) * step(ex + .044, ex + .034, x)
    for i in range(3): d += M[AGE] * .0024 * near(y - .054 - i * .0135 - .003 * math.cos(x * 40 + i), .0021) * step(.056, .026, x) * step(.05, .08, z)
    # Ears.
    k = M[EAR]; u, v, t = (x - M[WIDE] - .005) / k, (y + .006) / k, (z + .010) / k; u, t = spin(u, t, .38); v, t = spin(v, t, -.14)
    a = egg(u, v, t, .0090, .031, .0192); a = smax(a, -egg(u - .0088, v - .004, t - .001, .0075, .0205, .0110), .004); a = smin(a, egg(u - .001, v + .026, t - .003, .0058, .0084, .0074), .005)
    return smin(d, a * k, .008)
@njit(**fast)
def brows(M, x, y, z, high=.0065, lift=.0, long=1.0):
    """Hair that lies on the bone above the eyes."""
    u = (x - .012) / (.052 * long); h = M[BROW_Y] + .004 + .006 * math.sin(clamp(u, 0, 1) * 2.2) + lift * u; t = high * (1.0 - .72 * clamp(u, 0, 1) ** 1.6); g = math.sin((x * 1.0 + (y - h) * .8) * 1500)
    return smax(smax(abs(face(M, x, y, z) - .0008) - .0030 - .0007 * g, abs(y - h) - t, .002), max(max(-u, u - 1) * .05, .03 - z), .002)
@njit(**fast)
def eyeball(M, x, y, z): return ball(x - M[EYE_X], y - .0020, z - .0845 + M[EYE_R], M[EYE_R])

def skin_coat(M, H, red=.5, spots=0., lips=.04, more=None):
    def f(p, n, m):
        k = getattr(H, "BIG", 1.); x, y, z = np.abs(p[:, 0] - H.HX) / k, (p[:, 1] - H.HY) / k, (p[:, 2] - H.HZ) / k; g = lambda a, b, c, r: np.exp(-((x - a) ** 2 + (y - b) ** 2 + (z - c) ** 2) / r ** 2); e = M[EYE_X]
        r = red * (1.1 * g(0, M[TIP_Y], M[TIP_Z], .022) + .95 * g(.050, -.020, .064, .027) + 1.1 * g(M[WIDE] + .007, -.01, -.01, .028)); t, w = m["tone"] + .03, m["warm"] + .5 * r
        t += .07 * g(.047, -.004, .066, .018) + .05 * g(0, .004, .096, .010) - .15 * g(e, .011, .085, .016) - .05 * g(e, -.022, .080, .012); w += .10 * g(e, .011, .085, .016); t -= .05 * ramp(-.085, -.110, y) * (y > -.17)
        if spots: s = ramp(.72, .80, clouds(p, .008, 21)) * (g(.03, -.018, .085, .036) > .3); t -= spots * s; w += .5 * spots * s
        a = np.full(len(p), SKIN); l, b = M[LIP], M[MOUTH]; my = y - M[MOUTH_Y]; q = np.clip(x / b, 0, 1)
        on = (z > .062) & (x < b) & (my < l * (.62 + .60 * np.exp(-((x - b * .28) / (b * .32)) ** 2) - .9 * np.maximum(q - .5, 0))) & (my > -l * 2.0 * np.sqrt(1 - q ** 2) - .0005); a[on] = LIPS; t[on] += lips
        if more: a, t, w = more(p, n, m, x, y, z, a, t, w)
        return a, t, w, m["rough"] - .25 * r - .2 * on
    return f
def eyes_coat(M, H, iris=.0078, white=HAIR):
    def f(p, n, m):
        k = getattr(H, "BIG", 1.); s = np.sign(p[:, 0] - H.HX); x, y = np.abs(p[:, 0] - H.HX) / k - M[EYE_X], (p[:, 1] - H.HY) / k - .002; d = np.hypot(x + .0011, y + .0002); a = np.full(len(p), white); a[d < iris] = EYE; a[(d < iris * .43) | ((d > iris * .88) & (d < iris * 1.05))] = PUPIL
        t = np.full(len(p), .50); t += .30 * (d < iris * .9) * ramp(.002, -.005, y); t -= .30 * ramp(.0035, .0090, y); glint = np.hypot(x * s - .0024, y - .0034) < .0017; a[glint] = white; t[glint] = .95; b = y > .0145; a[b] = HAIR; t[b] = m["tone"][b] - .12; return a, t, np.full(len(p), .45), np.full(len(p), .25)
    return f

@njit(**fast)
def boot(s, y, z, K, top, r, foot, sole=.016, toe=1.0):
    """A boot around an ankle at s = 0: `K` the height of the ankle, `r` how thick the shaft is, `foot` the size beside one of 27 cm."""
    f = foot; fx = s - .05 * max(z, 0)
    leg = smin(bone(s, y, z, 0, top, .002, 0, mix(K, top, .62), -.010, r, r * .97), bone(s, y, z, 0, mix(K, top, .62), -.010, 0, K * 1.35, -.014 * f, r * .97, .0420 * f), .05); leg = smax(leg, y - top, .005)
    t = egg(fx / f, y / f - .068 + .10 * max(z / f - .03, 0), z / f - .050, .0450, .054, .122) * f; t = smin(t, egg(fx / f, y / f - .046 - .006 * (toe - 1), z / f - .112, .0480 * toe, .040 * toe, .060 * toe) * f, .03); t = smin(t, egg(fx / f, y / f - .086, z / f + .030, .0410, .058, .048) * f, .03)
    d = smin(leg, t, .030); return smax(d, sole - y, .005), leg, t

# The bones

class Rig:
    """`B` is the module of the body: SX SY SZ AX AY UPPER WRIST say where its arms are, HAND how large its hands. `leg`: hip, knee, ankle and toes."""
    def __init__(s, B, hips, spine, chest, neck, head, leg, shoulder=(.045, 0, .004)):
        s.B, s.leg = B, leg; far = lambda u: B.WRIST + (u - .565) * B.HAND; arm = lambda g, u: (g * (B.SX + B.AX * u), B.SY + B.AY * u, B.SZ)
        s.bones = [("Hips", None, hips), ("Spine", "Hips", spine), ("Chest", "Spine", chest), ("Neck", "Chest", neck), ("Head", "Neck", head)]; s.springs = []; s.ys = [b[2][1] for b in s.bones]
        for g, side_ in ((1, "Left"), (-1, "Right")):
            names = [("Shoulder", "Chest", (g * shoulder[0], B.SY + shoulder[1], B.SZ + shoulder[2])), ("UpperArm", "Shoulder", arm(g, 0)), ("LowerArm", "UpperArm", arm(g, B.UPPER)), ("Hand", "LowerArm", arm(g, B.WRIST)), ("Fingers", "Hand", arm(g, far(.692))), ("Grip", "Fingers", arm(g, far(.738)))]
            names += [(n, p, (g * leg[i][0], leg[i][1], leg[i][2])) for i, (n, p) in enumerate((("UpperLeg", "Hips"), ("LowerLeg", "UpperLeg"), ("Foot", "LowerLeg"), ("Toes", "Foot")))]
            s.bones += [(side_ + n, p if p in ("Hips", "Chest") else side_ + p, a) for n, p, a in names]
    def chain(s, name, parent, points, **k):
        last = parent
        for i, p in enumerate(points[:-1]): s.bones.append((f"{name}{i + 1}", last, tuple(round(float(v), 4) for v in p))); last = f"{name}{i + 1}"
        s.springs.append(dict(bones=[f"{name}{i + 1}" for i in range(len(points) - 1)], tip=[round(float(b - a), 4) for a, b in zip(points[-2], points[-1])], **{**dict(stiff=34., drag=7.5, gravity=.6, wind=.25, radius=.03), **k}))
    def torso(s, y):
        h, sp, c = s.ys[:3]; C, H = ramp(sp + .25 * (c - sp), c + .5 * (c - sp), y), ramp(sp + .1 * (c - sp), h + .1 * (sp - h), y); return {"Chest": C, "Spine": (1 - C) * (1 - H), "Hips": (1 - C) * H}
    def top(s, p, inner=-.045, outer=.080, chest=.14, bend=.05, pit=(-.135, -.085)):
        """A shirt or coat with its arms: `chest` is how far out the body alone counts, `pit` how far below the arm the body begins."""
        B = s.B; u, v = limb(B, p); y = p[:, 1]; L = side(p); a = ramp(inner, outer, u) * ramp(chest - .02, chest + .05, np.abs(p[:, 0]) + .05 * ramp(B.SY - .05, B.SY + .05, y)) * np.maximum(ramp(*pit, v), ramp(.30, .36, u) * ramp(-.20, -.16, v)); low = ramp(B.UPPER - bend, B.UPPER + bend, u)
        n = ramp(s.ys[3] - .02, s.ys[3] + .07, y) * (1 - a); o = {k: w * (1 - a) * (1 - n) for k, w in s.torso(y).items()}; h = ramp(B.WRIST - .03, B.WRIST + .025, u) * a
        return add(o, {"Neck": n * (1 - a)}, both("Shoulder", L, a * .22 * (1 - low)), both("UpperArm", L, a * .78 * (1 - low)), both("LowerArm", L, a * low * (1 - h)), both("Hand", L, h * low))
    def hands(s, p):
        B = s.B; u = limb(B, p)[0]; L = side(p); u = .565 + (u - B.WRIST) / B.HAND; w = (p[:, 2] - B.SZ) / B.HAND; h, f, g = ramp(.535, .590, u), ramp(.675, .705, u), ramp(.722, .750, u)
        thumb = (w > .058 + .22 * np.maximum(u - .66, 0)) & (u > .59) & (u < .735); f = np.where(thumb, 0, f); up = ramp(B.UPPER + .05, B.UPPER - .05, limb(B, p)[0])
        return add(both("UpperArm", L, up), both("LowerArm", L, (1 - h) * (1 - up)), both("Hand", L, h * (1 - f)), both("Fingers", L, h * f * (1 - g)), both("Grip", L, h * f * g))
    def legs(s, p):
        y = p[:, 1]; L = ramp(-.03, .03, p[:, 0]); hy, ky = s.leg[0][1], s.leg[1][1]; h = ramp(hy - .09, hy + .03, y); k = ramp(ky + .055, ky - .055, y)
        return {"Hips": h, "LeftUpperLeg": L * (1 - h) * (1 - k), "RightUpperLeg": (1 - L) * (1 - h) * (1 - k), "LeftLowerLeg": L * k * (1 - h), "RightLowerLeg": (1 - L) * k * (1 - h)}
    def boots(s, p):
        L = side(p); a, t = s.leg[2], s.leg[3]; f = ramp(a[1] + .085, a[1], p[:, 1]); q = ramp(t[2] - .03, t[2] + .02, p[:, 2]) * f; return add(both("LowerLeg", L, 1 - f), both("Foot", L, f - q), both("Toes", L, q))
    def head(s, p):
        n, h = s.ys[3:5]; q = p[:, 1] + .35 * np.clip(p[:, 2] - s.bones[4][2][2], 0, .15); k = ramp(h - .05, h + .04, q); c = ramp(n + .02, n - .04, p[:, 1]); return {"Head": k, "Neck": (1 - k) * (1 - c), "Chest": (1 - k) * c}
    def tails(s, p, all, mid, top, knee, wide=.25, on="Hips"):
        """Cloth that hangs from the hips on chains: `all` is a list of (name, angle), `mid` the middle it is counted from."""
        y = p[:, 1]; h = ramp(top + .03, top - .10, y); low = ramp(knee + .12, knee - .12, y); o = {on: 1 - h}; ang = np.arctan2(p[:, 0], p[:, 2] - mid); left = side(p)
        w = {n: np.exp(-((ang - t + np.pi) % (2 * np.pi) - np.pi) ** 2 / wide) * (1. if abs(math.sin(t)) < .02 else np.where((t > 0) == left, 1, .02)) for n, t in all}; total = sum(w.values())
        for n, k in w.items(): o[n + "1"] = k / total * h * (1 - low); o[n + "2"] = k / total * h * low
        return o
