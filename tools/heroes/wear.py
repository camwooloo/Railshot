"""What all heroes share between shape and paint: shares of bones, and paint for plain cloth, leather and metal."""
from kiln import *
# The palette, in the order of `AREAS` in hero.rs.
MAIN, SECOND, LINING, SCARF, TROUSERS, LEATHER, BOOTS, SKIN, HAIR, IRON, BRASS, EYE, PUPIL, FLAME, LIPS, CORE = range(16)

def side(p): return p[:, 0] > 0
def both(k, left, w): return {"Left" + k: w * left, "Right" + k: w * ~left}
def add(*all):
    o = {}
    for d in all:
        for k, v in d.items(): o[k] = o.get(k, 0) + v
    return o
def limb(B, p):
    """Along the arm of a body, and out towards the back of the hand."""
    x = np.abs(p[:, 0]) - B.SX; y = p[:, 1] - B.SY; return x * B.AX + y * B.AY, -x * B.AY + y * B.AX
def only(b): return lambda p: {b: np.ones(len(p))}

def plain(area):
    def f(p, n, m): return np.full(len(p), area), m["tone"], m["warm"], m["rough"] - .18 * m["edge"]
    return f
def value(f, p): return sampler(f)[1](p)
def line(x, wide): return ramp(wide, wide * .45, np.abs(x))
def out_of(f, p, n): return (unit(slope(sampler(f)[1], p, .003)) * n).sum(1)
def leather_paint(area, stitches=None):
    def f(p, n, m):
        t = m["tone"] + .06 * m["edge"]; scratch = ramp(.74, .80, clouds(p * [1, .25, 1], .006, 31)) * .10
        return np.full(len(p), area), t + scratch, m["warm"] + .10 * m["edge"], m["rough"] - .15 * m["edge"] + .2 * m["gap"]
    return f
def iron_paint(p, n, m):
    rust = ramp(.60, .74, clouds(p, .030, 41)) * (1 - m["edge"]); return np.full(len(p), IRON), m["tone"] + .10 * m["edge"] + .06 * rust, m["warm"] + .38 * rust, .46 + .3 * rust - .12 * m["edge"]
