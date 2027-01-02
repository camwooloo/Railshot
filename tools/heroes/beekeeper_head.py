"""The beekeeper's head: a lean, proud face that has seen many summers, silver hair in a knot, and a wide straw hat with its veil thrown back."""
from clay import *
from clay import fast, inl
# The middle of the head, held high on a long neck.
HX, HY, HZ = 0.0, 1.690, 0.030

@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    d = egg(x, y - .038, z + .016, .0765, .100, .101)
    # A narrow jaw that comes to a clear chin.
    d = smin(d, egg(x, y + .046, z - .020, .050, .060, .064), .050)
    d = smin(d, bone(x, y, z, .040, -.046, .002, .011, -.100, .056, .0120, .0115), .034)
    d = smin(d, egg(x, y + .100, z - .064, .0155, .0140, .0150), .020)
    # High cheekbones, and hollows below them.
    d = smin(d, egg(x - .044, y + .018, z - .054, .0230, .0165, .0220), .034)
    d = smax(d, -egg(x - .066, y + .054, z - .050, .012, .030, .032), .036)
    d = smax(d, -egg(x - .094, y - .038, z - .044, .020, .032, .028), .030)
    d = smin(d, bone(x, y, z, .012, .0275, .082, .054, .0330, .058, .0070, .0055), .020)
    # Eyes: long sockets, heavy upper lids with a lift at the outer end.
    d = smax(d, -egg(x - .0325, y - .0035, z - .0905, .0245, .0140, .0205), .012)
    e = ball(x - .0325, y - .0020, z - .0645, .0212)
    lift = .0016 + (x - .032) * .16
    lid = smax(e, -bone(x, y, z, .0125, -.0005, .090, .0540, .0050, .079, .0084, .0058), .0025)
    d = smin(d, lid, .0085)
    d -= .0016 * near(y - .0118 - lift, .0017) * step(.012, .020, x) * step(.058, .048, x) * step(.06, .075, z)
    d += .0014 * near(y - .0180 - lift, .0016) * step(.012, .020, x) * step(.058, .048, x) * step(.06, .075, z)
    d += .0006 * near(y + .0220 - (x - .033) * .28, .0018) * step(.014, .020, x) * step(.056, .046, x) * step(.05, .07, z)
    # Nose: a high, straight bridge and broad wings.
    n = bone(x, y, z, 0, .022, .0770, 0, -.010, .0925, .0072, .0086)
    n = smin(n, bone(x, y, z, 0, -.010, .0930, 0, -.0290, .1000, .0084, .0100), .010)
    n = smin(n, egg(x, y + .0320, z - .1030, .0108, .0092, .0095), .008)
    n = smin(n, egg(x - .0120, y + .0345, z - .0880, .0076, .0078, .0115), .007)
    n = smax(n, -egg(x - .0074, y + .0430, z - .0945, .0040, .0042, .0062), .004)
    d = smin(d, n, .013)
    d += .0011 * near(x - (.0235 + (-.040 - y) * .50), .0040) * step(-.036, -.046, y) * step(-.086, -.070, y) * step(.03, .06, z)
    # Mouth: full, closed, a little pulled up on her left.
    sm = .0022 * (1.0 if wx > HX else .2) * step(.006, .024, x)
    my = y + .0665 - sm
    d = smin(d, egg(x, y + .0665, z - .0700, .030, .024, .020), .018)
    up = smin(egg(x - .0070, my - .0058, z - .0855, .0130, .0068, .0088), egg(x - .0175, my - .0030, z - .0795, .0110, .0048, .0072), .006)
    lo = egg(x, my + .0070, z - .0845, .0190, .0090, .0100)
    d = smin(d, up, .0045); d = smin(d, lo, .0050)
    d += .0034 * near(my + .0008 * math.cos(x * 180), .0015) * step(.0275, .020, x) * step(.06, .075, z)
    d += .0022 * near(y + .0850, .0048) * step(.024, .012, x) * step(.05, .07, z)
    d += .0012 * near(x, .0032) * near(y + .0530, .0060) * step(.07, .085, z)
    # Lines of a life outdoors.
    for i in range(3):
        a = (i - 1) * .30
        d += .0005 * near((y - .0055) * math.cos(a) - (x - .057) * math.sin(a), .0012) * step(.056, .061, x) * step(.082, .070, x)
    for i in range(2): d += .0009 * near(y - .056 - i * .014 - .003 * math.cos(x * 40), .0020) * step(.05, .02, x) * step(.05, .08, z)
    # Ears with a ring of brass.
    ex, ey, ez = x - .0815, y + .006, z + .010
    ex, ez = spin(ex, ez, .36); ey, ez = spin(ey, ez, -.14)
    a = egg(ex, ey, ez, .0085, .030, .0185)
    a = smax(a, -egg(ex - .0085, ey - .004, ez - .001, .0072, .020, .0105), .004)
    a = smin(a, egg(ex - .001, ey + .025, ez - .003, .0055, .0080, .0070), .005)
    d = smin(d, a, .008)
    # A long neck with its two strong cords.
    n = bone(wx, wy, wz, 0, 1.44, -.020, 0, HY - .050, HZ - .030, .0470, .0405)
    n = smin(n, bone(x, y, z, .012, -.245, .008, .043, -.056, -.022, .0065, .0075), .026)
    return smin(d, n, .026)

@njit(**fast)
def eyes(wx, wy, wz):
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    return ball(x - .0325, y - .002, z - .0645, .0190)

@njit(**fast)
def hair(wx, wy, wz):
    """Combed back in fine ropes to a heavy knot, and two brows."""
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    # A cap of hair; the line on the forehead comes to a peak.
    a = math.atan2(x, y - .010); g = wave(a * 13 + 1.2 * math.sin(z * 24))
    c = egg(x, y - .040, z + .020, .0830, .1070, .1080) - .0035 * g - .0012 * math.sin(a * 60 + z * 40)
    # Free face: the line runs over the forehead, down the temples and back behind the ears.
    k = y - (.088 + .007 * math.cos(x * 60) - 1.3 * max(x - .050, 0))
    edge = max(k, .014 - z + .35 * min(y, 0))
    c += .0070 * step(.022, .0, edge)
    c = smax(c, -edge, .003)
    c = smax(c, -.060 - y + .30 * max(z + .02, 0), .012)
    # Knot at the back: a rope wound around itself.
    kx, ky, kz = wx - HX, y - .020, z + .150
    b = egg(kx, ky, kz, .050, .046, .040)
    t = math.atan2(ky, kx); m = math.sqrt(kx * kx + ky * ky)
    b -= .0050 * (wave(t * 1.0 + m * 150) - .5) + .0014 * math.sin(t * 24 + m * 260)
    c = smin(c, b, .010)
    for i in range(5):
        k = i / 4
        c = smin(c, tuft(x, y, z, (.012 + .030 * k, .0335 + .010 * k, .0960 - .010 * k * k), (.023 + .026 * k, .0370 + .0095 * k - .006 * k * k, .0940 - .015 * k), (.034 + .028 * k, .0425 + .006 * k - .014 * k * k, .0865 - .020 * k), .0025, .0031, .0005), .0015)
    return c

CX, CY, CZ = 0.0, .070, -.004
@njit(**inl)
def brim(a, r):
    """How high the brim is at this place: it dips at the sides, lifts in front, and is old enough to wave."""
    return .026 * math.cos(a) * r / .27 - .050 * (r / .27) ** 2 * abs(math.sin(a)) ** 1.5 + .010 * math.sin(a * 3 + .8) * (r / .27) ** 2 - .006 * (r / .27) ** 2
@njit(**inl)
def hat_space(wx, wy, wz):
    x, y, z = wx - HX, wy - HY - CY, wz - HZ - CZ
    x, y = spin(x, y, -.06); y, z = spin(y, z, .10)
    return x, y, z
@njit(**fast)
def hat(wx, wy, wz):
    """Straw, plaited in a long spiral, worn through at the edge."""
    x, y, z = hat_space(wx, wy, wz); a = math.atan2(x, z); r = math.sqrt(x * x + (z * .97) ** 2)
    c = smax(egg(x, y - .010, z, .0985, .0960, .1130), .0 - y, .01)
    c = smin(c, egg(x, y - .082, z, .066, .018, .078), .02)
    # A dent along the crown.
    c = smax(c, -egg(x, y - .118, z, .020, .022, .070), .022)
    c += .0016 * math.cos(y * 560) * step(.0, .01, y)
    edge = .262 + .010 * math.sin(a * 2 + 1) + .004 * math.sin(a * 11) + .002 * math.sin(a * 31)
    h = y - brim(a, r)
    b = smax(abs(h) - .0052 - .0012 * math.cos(r * 560 + a * .5), r - edge, .005) * .85
    b = smin(b, math.sqrt((r - edge + .002) ** 2 + h * h) - .0070 - .0010 * math.sin(a * 90 + r * 300), .003)
    c = smin(c, b, .012)
    inner = egg(x, y + .012, z, .0900, .1000, .1045)
    return smax(c, -inner, .004)

@njit(**fast)
def band(wx, wy, wz):
    """Cloth around the crown with a knot, and the veil: folded over the brim and hanging down behind her."""
    x, y, z = hat_space(wx, wy, wz); a = math.atan2(x, z); r = math.sqrt(x * x + z * z); b = abs(a)
    k = egg(x, y - .010, z, .0985, .0960, .1130)
    d = smax(abs(k - .0050) - .0055 - .0022 * wave(y * 130 + math.sin(a * 2)), abs(y - .030) - .019 - .003 * math.sin(a * 3), .005)
    # The veil lies on the brim behind, falls over its edge in soft folds.
    R = .279 + .010 * math.sin(a * 2 + 1)
    open_ = 1.28
    f = (wave(a * 9 + .8 * math.sin(a * 3)) - .55)
    top = smax(abs(y - brim(a, r) - .0145 - .003 * f) - .0052, max(r - R - .013, .100 - r), .006) * .85
    t = clamp((brim(a, R) - y) / .22, 0, 1.3)
    out = R + .004 + .020 * t - .060 * t * t + (.006 + .026 * t) * f + .004 * math.sin(a * 23 + t * 5) * t
    out += .006
    fall = smax(smax(abs(r - out) - .0050, y - brim(a, R) - .021, .006), brim(a, R) - .215 + .030 * math.cos(a * 2) * 0 + .018 * math.sin(a * 7) + .05 * step(2.2, 1.3, b) - y, .005) * .85
    v = smin(top, fall, .016)
    v = smax(v, (open_ + .10 * math.sin(y * 30) - b) * .15, .010)
    d = smin(d, v, .004)
    # Knot at her right.
    kx, ky, kz = x + .098, y - .030, z - .035
    d = smin(d, egg(kx, ky, kz, .014, .018, .020), .006)
    return d

@njit(**fast)
def rings(wx, wy, wz):
    """Below the ears."""
    x, y, z = abs(wx - HX) - .0830, wy - HY + .0480, wz - HZ + .008
    return math.sqrt((math.sqrt(y * y + z * z) - .0150) ** 2 + x * x) - .0026
