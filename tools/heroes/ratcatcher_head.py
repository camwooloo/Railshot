"""The ratcatcher's head: all nose and ears, a grin that knows something, and a stovepipe hat with a tenant."""
from flesh import *
HX, HY, HZ = 0., 1.345, .165; BIG = 1.02
M = measures(WIDE=.072, TALL=.098, DEEP=.100, JAW=.045, CORNER=.036, CORNER_Y=-.050, CHIN_Y=-.118, CHIN=.0135, CHIN_Z=.078, CHEEK_X=.046, CHEEK=.0225, BROW=.0085, BROW_Y=.0300, EYE_X=.0300, EYE_R=.0205, OPEN=.0066, TILT=-.14, TIP_Y=-.046, TIP_Z=.148, BUMP=.0220, NOSE=.0105, MOUTH_Y=-.077, MOUTH=.0340, LIP=.0048, EAR=1.42, AGE=1.0, HOLLOW=1.25)
@njit(**inl)
def at(x, y, z): return (x - HX) / BIG, (y - HY) / BIG, (z - HZ) / BIG
@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = at(wx, wy, wz); b = abs(x); yy = y - .010 * step(.008, .034, b) * step(-.05, -.07, y) * step(-.10, -.088, y); d = face(M, b, yy, z)
    d = smin(d, bone(b, y, z, 0, -.006, .078, 0, -.040, .134, .0135, .0095), .014)
    # Warts are honest.
    d = smin(d, min(ball(x - .030, y + .052, z - .0870, .0046), ball(x + .0105, y + .030, z - .1290, .0036)), .004)
    return smin(d * BIG, smin(bone(wx, wy, wz, 0, 1.16, .030, 0, HY - .060, HZ - .040, .048, .040), bone(abs(wx), wy, wz, .010, 1.19, .085, .034, HY - .060, HZ - .024, .008, .008), .016), .022)
@njit(**fast)
def eyes(wx, wy, wz): x, y, z = at(wx, wy, wz); return min(eyeball(M, abs(x), y, z), brows(M, abs(x), y, z, .0060, -.004)) * BIG
@njit(**fast)
def hair(wx, wy, wz):
    """Thin grey strings from under the hat, tufts for brows, and a goatee he is proud of."""
    X, y, z = at(wx, wy, wz); x = abs(X); s = 0 if X > 0 else 7; d = smax(egg(x, y - .039, z + .020, .0765, .1030, .1060), max(.030 - y - .5 * max(-z, 0) + .3 * max(z, 0), z - .045), .006)
    for r in range(2):
        for i in range(8):
            a = 1.45 + i * .225 + r * .11; c, t = math.cos(a), math.sin(a); w = luck(i + s, r, 3); l = .085 + .060 * w
            d = smin(d, tuft(x, y, z, ((.074 - .004 * r) * t, .045, .100 * c - .018), ((.094 + .010 * r) * t, -.010 - .01 * w, .118 * c - .020), ((.100 + .020 * w) * t, -l, (.126 + .02 * w) * c - .016), .0125, .0120, .0010, 4., .7), .0020)
    for i in range(7): k = (i - 3) / 3; w = luck(i, 5, 2); d = smin(d, tuft(X, y, z, (.010 * k, -.112, .082), (.013 * k, -.140, .100), (.007 * k + .012, -.190 - .030 * w, .110 + .012 * w), .0066, .0072, .0008), .002)
    return d * BIG
@njit(**fast)
def specs(wx, wy, wz):
    """Small round glasses low on the nose, and a ring in one ear."""
    X, y, z = at(wx, wy, wz); x = abs(X); q = math.sqrt((x - .030) ** 2 + (y + .016) ** 2); zz = .1120 - .5 * max(x - .030, 0) ** 1.0 * .5; d = math.sqrt((q - .0205) ** 2 + (z - zz) ** 2) - .0022; d = min(d, bone(x, y, z, 0, -.010, .126, .012, -.008, .1140, .0019, .0019)); d = min(d, bone(x, y, z, .050, -.012, .106, .082, .010, -.008, .0018, .0018))
    return min(d, math.sqrt((math.sqrt((y + .050) ** 2 + (z + .012) ** 2) - .0095) ** 2 + (X + M[WIDE] + .012) ** 2) - .0021) * BIG
@njit(**inl)
def bend(h):
    """Where the middle of the pipe is at this height: to one side, and back again."""
    return .034 * math.sin(h * 10.5) * step(0, .10, h) - .10 * h, -.13 * h - .030 * math.sin(h * 14) * step(0, .1, h)
@njit(**inl)
def hat_space(wx, wy, wz):
    x, y, z = wx - HX, wy - HY - .060, wz - HZ + .016; y, z = spin(y, z, .06); x, y = spin(x, y, .05); return x, y, z
@njit(**fast)
def hat(wx, wy, wz):
    """A tall pipe of felt with a bad fold in the middle, its lid half torn off."""
    x, y, z = hat_space(wx, wy, wz); cx, cz = bend(clamp(y, 0, .40)); qx, qz = x - cx, z - cz; a = math.atan2(qx, qz); k = clamp(y / .36, 0, 1); R = .0965 - .030 * k * (1 - k) * 2 + .018 * k * k
    r = math.sqrt(qx * qx + (qz * .90) ** 2); w = .0100 * (wave(y * 62 + .9 * math.sin(a + 1)) - .5) * near(y - .185, .05) + .0045 * math.sin(a * 3 + y * 20); rim = .360 + .012 * math.sin(a * 2 + 1) + .005 * math.sin(a * 9); o = r - R - w
    d = smax(abs(o + .004) * .9 - .0045, max(-y, y - rim), .004)
    # The brim, narrow and wavy.
    b = math.sqrt(x * x + (z * .92) ** 2); h = y - .004 - .022 * math.cos(2 * math.atan2(x, z)) * step(.09, .16, b) * -1 - .008 * math.sin(3 * math.atan2(x, z)) * step(.1, .16, b); e = .158 + .006 * math.sin(a * 7) + .003 * math.sin(a * 17); d = smin(d, smax(abs(h) * .9 - .0048, max(b - e, .092 - b), .004), .010); d = smin(d, math.sqrt((b - e) ** 2 + h * h) - .0066, .003)
    # The lid, hinged at the back.
    lx, lz = bend(.36); py, pz = y - .366, z - lz + .088; py, pz = spin(py, pz, -.80); px = x - lx; f = math.sqrt(px * px + (pz - .090) ** 2); d = smin(d, smax(abs(py - .006 * math.cos(f * 30)) - .0046, f - .098 - .004 * math.sin(6 * math.atan2(px, pz - .09)), .004), .004)
    # A patch.
    q = max(abs(a - .75) * .085 - .026, abs(y - .270) - .030); return smin(d, smax(abs(o - .003) - .0036, q, .003), .002)
@njit(**fast)
def ribbon(wx, wy, wz):
    """The band, with a ticket and a candle end."""
    x, y, z = hat_space(wx, wy, wz); cx, cz = bend(clamp(y, 0, .4)); qx, qz = x - cx, z - cz; r = math.sqrt(qx * qx + (qz * .90) ** 2); a = math.atan2(qx, qz); k = clamp(y / .36, 0, 1); R = .0965 - .060 * k * (1 - k) + .018 * k * k; d = smax(abs(r - R - .0045 - .0045 * math.sin(a * 3 + y * 20)) - .0050, abs(y - .036 - .006 * math.sin(a * 2)) - .0185, .004)
    px, pz = spin(x, z, .55); q = brick(px + .01, y - .062, pz - .104 - .0, .018, .027, .0022, .002); return min(d, q)
@njit(**inl)
def guest(wx, wy, wz):
    x, y, z = hat_space(wx, wy, wz); lx, lz = bend(.36); return x - lx, y - .372, z - lz - .062
@njit(**fast)
def tenant(wx, wy, wz):
    """The rat that lives in the hat, with both paws on the edge."""
    from_ = guest(wx, wy, wz); x, y, z = from_; x, z = spin(x, z, -.20); k = 1.45; X, Y, Z = abs(x) / k, y / k, z / k
    d = egg(X, Y - .010, Z + .010, .0200, .0190, .030); d = smin(d, bone(X, Y, Z, 0, .004, .012, 0, -.002, .040, .0120, .0052), .012); d = smin(d, egg(X, Y + .030, Z + .028, .030, .040, .030), .022); d -= .0010 * math.sin(Y * 700 + 5 * math.sin(Z * 190) + X * 300); e = egg(X - .0175, Y - .031, Z + .008, .0135, .0150, .0045); e = smax(e, -egg(X - .0175, Y - .031, Z + .003, .0090, .0105, .0040), .002); d = smin(d, e, .004); d = smin(d, bone(X, Y, Z, .016, -.030, .002, .019, -.018, .030, .0060, .0052), .005); return min(d, ball(X, Y + .001, Z - .0450, .0042)) * k
@njit(**fast)
def spark(wx, wy, wz): x, y, z = guest(wx, wy, wz); x, z = spin(x, z, -.20); return ball(abs(x) - .0185, y - .0195, z - .0165, .0078)
