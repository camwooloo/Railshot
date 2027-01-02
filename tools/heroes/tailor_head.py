"""The tailor's head: linen drawn over an egg of wood, without a face but for two crosses of chalk, and a crown of pins."""
from flesh import *
HX, HY, HZ = 0., 2.060, .016
@njit(**fast)
def skull(wx, wy, wz):
    x, y, z = wx - HX, wy - HY, wz - HZ; s = abs(x); d = egg(x, y - .018, z + .008, .0735, .0960, .0880); d = smin(d, egg(x, y + .060, z - .006, .0480, .0620, .0600), .07)
    # Only the idea of a face: the plane of a brow and a nose.
    d = smin(d, bone(x, y, z, 0, .012, .070, 0, -.034, .0790, .010, .0085), .035); d = smax(d, -egg(s - .034, y - .004, z - .094, .024, .016, .020), .030)
    for p in (0.0,): d += .0024 * near(x, .0020) - .0011 * near(s - .0045, .0026)
    a = math.atan2(z + .008, s); d += (.0022 * near(a * .08 + .010, .0020)) * step(.02, .05, s); c = abs(y - .075 + .15 * abs(z)) ; d += .0016 * near(c, .002) * step(.05, -.02, z)
    # A darn, and a dart below the chin.
    k = abs(x - .040 - .25 * (y + .035)) ; d -= .0016 * near(k, .0018) * step(-.066, -.058, y) * step(-.010, -.018, y) * step(.0, .03, z)
    for i in range(5): d -= .0018 * near(y + .056 - .0095 * i - .2 * (x - .04), .0015) * step(.011, .008, k) * step(.0, .03, z)
    return smin(d, bone(x, y, z, 0, -.085, -.004, 0, -.118, -.006, .036, .030), .020)
@njit(**fast)
def crown(wx, wy, wz):
    """A cushion, tied like a tomato, on a band of velvet."""
    x, y, z = wx - HX, wy - HY - .088, wz - HZ + .016; y, z = spin(y, z, -.14); x, y = spin(x, y, -.10); a = math.atan2(x, z); r = math.sqrt(x * x + z * z); d = egg(x, y - .030, z, .104, .050, .112) - .0085 * (wave(a * 4) - .7) * step(.0, .03, r); d = smax(d, -egg(x, y - .086, z, .028, .022, .028), .02); d = smax(d, -.006 - y, .012); d = smin(d, egg(x, y - .070, z, .010, .010, .010), .004); b = smax(abs(r - .0905) - .0085, abs(y + .006) - .0150, .005); return smax(smin(d, b, .004), -egg(x, y + .060, z + .002, .078, .0800, .0920), .004)
@njit(**fast)
def pins(wx, wy, wz):
    """Long pins with heads of brass and pearl."""
    x, y, z = wx - HX, wy - HY - .088, wz - HZ + .016; y, z = spin(y, z, -.14); x, y = spin(x, y, -.10); d = 9.0
    for i in range(11): a = (i - 5) * .42 + 3.1416; c, s = math.cos(a), math.sin(a); l = .125 - .010 * abs(i - 5) + .012 * (i % 2); t = .62 + .04 * abs(i - 5); ux, uy, uz = s * math.sin(t), math.cos(t), c * math.sin(t); px, py, pz = s * .066, .050, c * .068; d = min(d, bone(x, y, z, px, py, pz, px + ux * l, py + uy * l, pz + uz * l, .0021, .0019)); d = min(d, ball(x - px - ux * l, y - py - uy * l, z - pz - uz * l, .0092 - .0025 * (i % 2)))
    # A needle through the brow.
    return min(d, bone(x, y, z, .050, .010, .096, -.018, .040, .124, .0019, .0011))
