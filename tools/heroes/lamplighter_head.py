"""The lamplighter's head: an old face with a great moustache, under a flat cap."""
from clay import *
from clay import fast, inl
# The middle of the head, which leans forward from heavy shoulders.
HX, HY, HZ = 0.0, 1.735, 0.050

@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    d = egg(x, y - .040, z + .018, .086, .105, .108)
    # Cheeks, jaw and a broad chin.
    d = smin(d, egg(x, y + .060, z - .018, .070, .066, .074), .045)
    d = smin(d, ball(x - .060, y + .062, z + .006, .024), .040)
    d = smin(d, bone(x, y, z, .058, -.070, .006, .018, -.118, .062, .020, .020), .030)
    d = smin(d, egg(x, y + .116, z - .066, .030, .022, .022), .022)
    d = smin(d, egg(x - .053, y + .014, z - .056, .027, .017, .028), .022)
    # Hollow below the cheekbone.
    d = smax(d, -egg(x - .078, y + .052, z - .052, .016, .030, .034), .035)
    # Temples.
    d = smax(d, -egg(x - .104, y - .040, z - .046, .022, .034, .030), .030)
    # The heavy bone above the eyes.
    d = smin(d, bone(x, y, z, .010, .027, .093, .060, .031, .068, .0125, .012), .016)
    # Sockets.
    d = smax(d, -egg(x - .034, y - .004, z - .098, .024, .0135, .022), .012)
    # Lids, around a ball.
    e = ball(x - .0335, y - .002, z - .0705, .0195)
    lid = smax(e, -bone(x, y, z, .012, -.0015, .094, .056, -.0035, .084, .0052, .0044), .003)
    d = smin(d, lid, .006)
    # Bags below the eyes.
    d = smin(d, bone(x, y, z, .020, -.019, .088, .050, -.015, .076, .0045, .0040), .008)
    d += .0016 * near(y + .027 - (x - .035) * .25, .0022) * step(.012, .02, x) * step(.062, .05, x) * step(.05, .07, z)
    # Nose: a strong bridge with a bump, a round end, wings.
    n = bone(x, y, z, 0, .020, .094, 0, -.010, .113, .0095, .0125)
    n = smin(n, bone(x, y, z, 0, -.010, .113, 0, -.036, .124, .0115, .0155), .012)
    n = smin(n, egg(x, y + .040, z - .127, .0165, .0140, .0140), .010)
    n = smin(n, egg(x - .0165, y + .043, z - .109, .0095, .0095, .0135), .009)
    n = smax(n, -egg(x - .0095, y + .054, z - .117, .0050, .0060, .0080), .005)
    d = smin(d, n, .014)
    # Folds from the nose down beside the mouth.
    d += .0030 * near(x - (.026 + (-.040 - y) * .55), .0042) * step(-.036, -.046, y) * step(-.100, -.080, y) * step(.03, .06, z)
    # Mouth: the lower lip is all that shows.
    d = smin(d, egg(x, y + .088, z - .088, .025, .0075, .010), .008)
    d += .004 * near(y + .100, .006) * step(.032, .018, x) * step(.05, .07, z)
    # Crow's feet and lines on the forehead.
    for i in range(3):
        a = (i - 1) * .32
        d += .0011 * near((y - .004) * math.cos(a) - (x - .060) * math.sin(a), .0014) * step(.060, .066, x) * step(.088, .076, x)
    for i in range(3): d += .0013 * near(y - .052 - i * .013 - .003 * math.cos(x * 40 + i), .0022) * step(.06, .03, x) * step(.05, .08, z)
    d += .002 * near(x - .0065 - (y - .03) * .1, .0022) * step(.014, .022, y) * step(.048, .038, y) * step(.08, .09, z)
    # Ears.
    ex, ey, ez = x - .091, y + .008, z + .012
    ex, ez = spin(ex, ez, .42)
    ey, ez = spin(ey, ez, -.16)
    a = egg(ex, ey, ez, .0100, .036, .0220)
    a = smax(a, -egg(ex - .010, ey - .004, ez - .001, .0085, .024, .0125), .005)
    a = smin(a, egg(ex - .002, ey + .004, ez - .012, .006, .010, .005), .004)
    a = smin(a, egg(ex - .001, ey + .030, ez - .004, .0070, .0100, .0090), .006)
    d = smin(d, a, .009)
    # Neck.
    n = bone(wx, wy, wz, 0, 1.50, -.035, 0, HY - .045, HZ - .030, .066, .060)
    n = smin(n, bone(x, y, z, .020, -.24, .035, .066, -.060, -.018, .012, .013), .020)
    d = smin(d, n, .030)
    return d

@njit(**fast)
def eyes(wx, wy, wz):
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    return ball(x - .0335, y - .002, z - .0705, .0172)

@njit(**fast)
def beard(wx, wy, wz):
    """Moustache, brows, whiskers and the hair below the cap. White as ash, yellowed by lamp oil at its ends."""
    x, y, z = abs(wx - HX), wy - HY, wz - HZ
    d = 1.0
    # The moustache in heavy strands that sweep out and turn up at their ends.
    for i in range(7):
        t = i / 6
        r = .0078 + .0030 * math.sin(t * 3.1)
        b = (.040 + .006 * t, -.060 - .020 * t, .114 - .006 * t)
        c = (.082 - .006 * t, -.078 - .022 * t, .082 - .008 * t)
        d = smin(d, tuft(x, y, z, (.002 + .002 * t, -.050 - .006 * t, .122 - .003 * t), b, c, r * .9, r * 1.5, r * 1.2), .0020)
        d = smin(d, tuft(x, y, z, c, (.116 - .012 * t, -.066 - .018 * t, .060 - .006 * t), (.126 - .016 * t, -.044 - .020 * t + .008 * luck(i, 1, 2), .046), r * 1.25, r * .95, .0014), .0030)
    # Brows: tufts that fan outwards.
    for i in range(6):
        t = i / 5
        d = smin(d, tuft(x, y, z, (.010 + .040 * t, .024 + .008 * math.sin(t * 2.4), .104 - .022 * t * t), (.024 + .044 * t, .037 + .008 * t - .008 * t * t, .103 - .028 * t), (.042 + .046 * t, .046 + .008 * t - .016 * t * t, .090 - .038 * t), .0060, .0075 - .001 * t, .0010), .0015)
    # Whiskers from the ear along the jaw.
    for i in range(8):
        t = i / 7
        d = smin(d, tuft(x, y, z, (.084 - .010 * t, .036 - .100 * t, .010 + .020 * t), (.097 - .020 * t, -.012 - .088 * t, .024 + .024 * t), (.106 - .028 * t + .008 * luck(i, 4, 1), -.058 - .082 * t, .010 + .030 * t), .0110, .0130, .0010), .0020)
    # Hair at the back: three rows that overlap.
    for r in range(3):
        for i in range(6):
            a = 1.72 + i * .26 + r * .13; s, c = math.sin(a), math.cos(a); w = luck(i, r, 3)
            h = .030 - .034 * r; o = .0035 * (2 - r)
            d = smin(d, tuft(x, y, z, ((.082 + o) * s, h + .036, (.100 + o) * c - .016), ((.098 + o) * s, h - .008, (.114 + o) * c - .016), ((.104 + o) * s + .010, h - .050 - .020 * w, (.122 + o) * c - .020 + .01 * w), .016, .0175, .0012, 4.0), .0020)
    return d

CX, CY, CZ = 0.0, .078, .006
@njit(**fast)
def cap(wx, wy, wz):
    """A flat cap: eight cloth panels pulled forward over a stiff peak."""
    x, y, z = wx - HX, wy - HY - CY, wz - HZ - CZ
    x, y = spin(x, y, .07)
    y, z = spin(y, z, -.10)
    a = math.atan2(x, z); q = math.sqrt(x * x + z * z)
    # The crown hangs over its band, more in front and to her left.
    k = 1 + .05 * math.cos(a) + .07 * math.sin(a)
    c = egg(x - .010, y - .022, z - .006, .136 * k, .050, .148 * k)
    c = smin(c, egg(x - .006, y - .010, z - .020, .124, .040, .132), .03)
    # Seams between panels, and folds that run to them.
    s = abs(math.sin(a * 4 + .2))
    c += .0035 * math.exp(-s * 9) * step(.02, .05, q) * step(-.015, .01, y)
    c -= .0045 * (wave(a * 9 + 2.2 * math.sin(a * 2)) - .5) * step(.085, .125, q) * step(.045, .01, y)
    band = max(abs(y + .020) - .019, abs(egg(x, 0, z, .098, 1, .114)) - .006)
    band = egg(x, (y + .018) * .0, z, .102, 1, .117)
    band = smax(max(band, -band - .012), abs(y + .022) - .021, .005)
    c = smin(c, band, .010)
    # The peak bends down in front.
    py = y + .022 + .16 * x * x / .11 + .30 * (z - .09)
    p = egg(x, 0, z - .070, .094, 1, .104)
    p = smax(smax(p, abs(py) - .0062, .005), -(z - .060), .01)
    c = smin(c, p, .006)
    # Button on top, badge with a flame in front.
    c = smin(c, egg(x - .012, y - .074, z, .012, .006, .012), .004)
    # Open from below.
    inner = egg(x, y + .012, z, .092, .062, .106)
    c = smax(c, -inner, .004)
    # A flame of brass in front, and two long matches behind the band.
    c = min(c, smin(egg(x - .004, y - .002, z - .127, .0105, .0135, .006), bone(x, y, z, .004, .008, .128, .009, .024, .130, .0065, .0012), .005))
    for i in (0, 1): c = min(c, min(bone(x, y, z, .104 + .004 * i, -.030, .030 - .016 * i, .122 + .006 * i, .075, .012 - .030 * i, .0032, .0032), ball(x - .123 - .006 * i, y - .078, z - .011 + .030 * i, .0060)))
    return c
