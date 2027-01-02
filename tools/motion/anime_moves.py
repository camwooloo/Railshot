"""How anime characters move: light, quick and sure. Our own movements. python anime_moves.py [file.glb]

Moves that end in running are laid over the steps of `sprint` and end at its first picture, so that the feet go on as they were."""
import os, sys
sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from motion import *

# Name, parent, place at rest: as `skeleton` and `stretch` in crates/engine/src/kit/anime.rs make them.
def _bones():
    b = [("Hips", None, (0, 1.0671, -.0005)), ("Spine", "Hips", (0, 1.1669, -.0005)), ("Chest", "Spine", (0, 1.2770, -.0052)), ("Neck", "Chest", (0, 1.4720, -.0138)), ("Head", "Neck", (0, 1.5301, -.0059))]
    for s, n in ((1, "Left"), (-1, "Right")):
        b += [(n + "Shoulder", "Chest", (s * .0324, 1.4420, -.01)), (n + "UpperArm", n + "Shoulder", (s * .13, 1.4290, -.0119)), (n + "LowerArm", n + "UpperArm", (s * .2734, 1.2242, -.0119)), (n + "Hand", n + "LowerArm", (s * .4025, 1.0398, -.0119)),
              (n + "Fingers", n + "Hand", (s * .4444, .9800, -.0119)), (n + "Grip", n + "Fingers", (s * .4650, .9505, -.0119)), (n + "UpperLeg", "Hips", (s * .0743, 1.0320, -.0005)), (n + "LowerLeg", n + "UpperLeg", (s * .0802, .5485, .0033)),
              (n + "Foot", n + "LowerLeg", (s * .0831, .0850, -.0138)), (n + "Toes", n + "Foot", (s * .0880, .0250, .0804))]
    return b
BODY = Body(_bones(), heel=-.055, ball=.094, toes=62)
REST = 1.0671

C = lambda p, at=0., n=1: math.cos(2 * math.pi * n * (p - at))
def ease(a, b, t): x = min(max((t - a) / (b - a), 0), 1); return x * x * (3 - 2 * x)
def mix(a, b, k): return [x + (y - x) * k for x, y in zip(np.atleast_1d(a), np.atleast_1d(b))]

# Steps: for every moment of one the whole pose. 0 is when the left foot comes down.

def arms(p, back, swing, out, elbow, more, at=.04):
    def arm(shift): s = -C(p, shift + at); return [back + swing * s, out - .12 * swing * s, 8 + 6 * s, elbow + more * s, 20, 4 - 5 * C(p, shift + .15)]
    return dict(al=arm(0), ar=arm(.5))
def feet(p, *a): return dict(fl=foot_path(p, *a[:4], a[4], a[5], *a[6:]), fr=foot_path(p + .5, *a[:4], -a[4], -a[5], *a[6:]))

def sprint(p):
    """Full speed: 8.8 m/s, four steps a second, and most of each in the air."""
    return dict(**feet(p, 8.8, .50, .19, .34, .055, 2, 4, 62, .50, .42, 62), hip=(.012 * C(p, .10), -.085 - .038 * C(p, .10, 2), .05), hr=(16 + 3 * C(p, .16, 2), -13 * C(p, .02), 3.5 * C(p, .10)),
        ch=(23 + 3 * C(p, .20, 2), 15 * C(p, .04), -3 * C(p, .14)), hd=(5 + 2.5 * C(p, .26, 2), 2 * C(p, .08), -1 * C(p, .2)), sl=(3 - 3 * C(p, .2, 2), -10 * C(p, .04)), sr=(3 - 3 * C(p, .2, 2), 10 * C(p, .04)),
        cl=.62, cr=.62, **arms(p, -4, 56, 20, 92, 20))
def run(p):
    return dict(**feet(p, 5., .64, .27, .36, .06, 3, 7, 56, .33, .42, 40), hip=(.016 * C(p, .13), -.080 - .034 * C(p, .13, 2), .02), hr=(9 + 2.5 * C(p, .18, 2), -11 * C(p, .03), 3.5 * C(p, .13)),
        ch=(13 + 2.5 * C(p, .21, 2), 12 * C(p, .05), -3 * C(p, .17)), hd=(3 + 2 * C(p, .26, 2), 2 * C(p, .08), -1 * C(p, .2)), sl=(1 - 2 * C(p, .2, 2), -7 * C(p, .05)), sr=(1 - 2 * C(p, .2, 2), 7 * C(p, .05)),
        cl=.5, cr=.5, **arms(p, -6, 42, 20, 80, 16))
def walk(p):
    return dict(**feet(p, 1.5, 1.0, .60, .41, .055, 5, 20, 44, .085, .36, 12), hip=(.022 * C(p, .31), -.052 + .018 * C(p, .36, 2), .008 * C(p, .2, 2)), hr=(2 + C(p, .1, 2), -8 * C(p, .01), 3.5 * C(p, .21)),
        ch=(1 + 1.3 * C(p, .14, 2), 6 * C(p, .05), -2.5 * C(p, .30)), hd=(1 + 1.2 * C(p, .21, 2), 1.5 * C(p, .10), -1 * C(p, .4)), sl=(-1 * C(p, .15, 2), -3 * C(p, .05)), sr=(-1 * C(p, .15, 2), 3 * C(p, .05)),
        cl=.3, cr=.3, **arms(p, 1, 23, 14, 22, 10, .07))
def crouch(p):
    """Low, with the chest ahead and the hands ready."""
    return dict(**feet(p, 2.4, .80, .56, .46, .10, 14, 12, 40, .09, .40, 12), hip=(.02 * C(p, .3), -.36 + .014 * C(p, .34, 2), -.06), hr=(24 + 1.5 * C(p, .1, 2), -8 * C(p, .02), 3 * C(p, .2)),
        ch=(36 + 1.5 * C(p, .16, 2), 8 * C(p, .06), -2 * C(p, .3)), hd=(4 + C(p, .2, 2), 2 * C(p, .1), 0), sl=(0, 6), sr=(0, 6), cl=.35, cr=.35, **arms(p, 26, 16, 24, 74, 8, .07))

def steps(name, seconds, pose):
    m = Move(name, seconds, True); m.n = max(m.n, 24); return take(m, lambda t: pose(t / seconds))
def take(m, pose):
    """Fill every track from a pose for each moment."""
    m.t = np.arange(m.n + 1) / m.n * m.seconds; all = [pose(t) for t in m.t]
    for k in all[0]: m.raw[k] = np.array([np.atleast_1d(np.array(a[k], float)) for a in all])
    return m
def whole(pose): return {**{k: v for k, v in BASE.items()}, **pose}
def over(m, pose, k, lay=None):
    """The steps of `pose`, and above them what the keys of `m` say, as far as `k` lets it. The steps end at their first picture."""
    own = m.tracks(BODY); m.keys, m.world = {}, []
    def at(t):
        i = round(t / m.seconds * m.n); p = whole(pose(t)); w = k(t)
        return {n: mix(own[n][i], p[n], w) for n in own}
    return take(m, at)
TS = .50
def sprinting(seconds): return lambda t: sprint(1 - (seconds - t) / TS)
def quick(name, seconds, loop=False, soft=None):
    m = Move(name, seconds, loop, soft); m.n = round(seconds * 60); m.t = np.arange(m.n + 1) / m.n * seconds; return m

# In the air

FALL = dict(hip=(0, .0, 0), hr=(6, 0, 0), ch=(10, 0, 0), hd=(10, 0, 0), fl=(.13, .17, .27, -22, 8), fr=(-.11, -.27, .22, -48, -6), al=(18, 66, 0, 40, 0, -8), ar=(-4, 60, 0, 44, 0, -8), cl=.1, cr=.1, sl=(8, 0), sr=(8, 0), gl=0, gr=0)

def fall():
    m = Move("Fall", 1.0, True)
    def at(t):
        w, v = C(t, 0), C(t, .25); f = whole(FALL)
        return {**f, "hr": (6 + 1.5 * w, 3 * v, 2 * w), "ch": (10 + 2 * v, -3 * v, -2 * w), "hd": (11 - v, 0, 0), "fl": (.13, .17 + .035 * w, .27 + .02 * v, -22, 8), "fr": (-.11, -.27 - .035 * w, .22 - .02 * v, -48, -6),
                "al": (18 + 10 * v, 66 + 8 * w, 0, 40 + 5 * v, 0, -8 - 6 * v), "ar": (-4 - 10 * v, 60 + 8 * v, 0, 44 - 5 * w, 0, -8 + 6 * w)}
    return take(m, at)

def jump():
    """Off the right foot, the left knee leads, and both arms throw the body up."""
    m = quick("Jump", .50)
    m.at(0, hip=(0, -.08, .02), hr=(12, -6, 0), ch=(20, 8, 0), hd=(0, 0, 0), fr=(-.09, -.30, .0, -50, -4), fl=(.10, .12, .16, -20, 4), al=(-30, 16, 0, 60, 0, 0), ar=(20, 16, 0, 70, 0, 0), cl=.5, cr=.5, sl=(0, 0), sr=(0, 0))
    m.at(.09, hip=(0, .03, .04), hr=(6, -10, 0), ch=(4, 10, 0), hd=(-8, 0, 0), fr=(-.08, -.42, .07, -68, -4), fl=(.10, .30, .50, -14, 4), al=(-46, 26, 0, 46, 0, 0), ar=(112, 22, 0, 62, 0, 0), cl=.35, cr=.35, sl=(10, 0), sr=(16, 6))
    m.at(.24, hip=(0, .02, .02), hr=(4, -5, 0), ch=(4, 5, 0), hd=(0, 0, 0), fr=(-.09, -.40, .22, -62, -4), fl=(.11, .30, .46, -18, 6), al=(-20, 48, 0, 42, 0, -4), ar=(66, 46, 0, 54, 0, -6), cl=.2, cr=.2, sl=(9, 0), sr=(12, 0))
    return m.at(.50, **FALL)

def air_jump():
    """Both knees are pulled up and kicked down again, and the arms beat down with them."""
    m = quick("AirJump", .48)
    m.at(0, **{**FALL, "hr": (14, 0, 0), "fl": (.11, .22, .44, -25, 6), "fr": (-.11, .10, .40, -40, -6), "al": (60, 70, 0, 30, 0, 0), "ar": (60, 70, 0, 30, 0, 0)})
    m.at(.07, hip=(0, -.02, 0), hr=(26, 0, 0), ch=(34, 0, 0), hd=(8, 0, 0), fl=(.11, .24, .62, -28, 6), fr=(-.11, .18, .56, -34, -6), al=(50, 92, 0, 24, 0, 8), ar=(50, 92, 0, 24, 0, 8), cl=.2, cr=.2)
    m.at(.19, hip=(0, .05, .02), hr=(-2, 0, 0), ch=(-4, 0, 0), hd=(-8, 0, 0), fl=(.10, .04, .02, -62, 4), fr=(-.10, -.16, .03, -66, -4), al=(-24, 26, 0, 16, 0, -10), ar=(-24, 26, 0, 16, 0, -10), cl=.1, cr=.1)
    m.at(.30, hr=(2, 0, 0), ch=(2, 0, 0), fl=(.11, .10, .12, -45, 6), fr=(-.10, -.24, .10, -58, -5), al=(-4, 44, 0, 28, 0, -4), ar=(-14, 42, 0, 30, 0, -4))
    return m.at(.48, **FALL)

def dash_jump():
    """One long leap: one leg far ahead and the other far behind, and the body stretched between them."""
    m = quick("DashJump", 1.0)
    m.at(0, hip=(0, -.14, .05), hr=(24, -10, 0), ch=(34, 12, 0), hd=(4, 0, 0), fr=(-.08, -.46, .0, -58, -4), fl=(.09, .22, .24, -10, 4), al=(-50, 18, 0, 60, 0, 0), ar=(40, 18, 0, 80, 0, 0), cl=.6, cr=.6)
    m.at(.10, hip=(0, .05, .06), hr=(14, -20, 0), ch=(16, 20, 0), hd=(-4, 0, 0), fr=(-.07, -.70, .22, -82, -4), fl=(.08, .52, .42, -4, 4), al=(-62, 34, 0, 24, 0, 0), ar=(108, 24, 0, 28, 0, 0), cl=.3, cr=.3, sl=(4, -10), sr=(14, 12))
    m.at(.34, hip=(0, .05, .05), hr=(16, -18, 0), ch=(18, 18, 0), hd=(0, 0, 0), fr=(-.07, -.68, .34, -88, -4), fl=(.08, .56, .46, 2, 4), al=(-52, 46, 0, 22, 0, -6), ar=(92, 38, 0, 26, 0, -6), cl=.15, cr=.15, sl=(4, -8), sr=(12, 10))
    m.at(.62, hip=(0, .02, .02), hr=(14, -8, 0), ch=(20, 8, 0), hd=(6, 0, 0), fr=(-.09, -.44, .32, -64, -5), fl=(.11, .36, .34, -8, 6), al=(-14, 62, 0, 32, 0, -8), ar=(40, 58, 0, 36, 0, -8))
    return m.at(1.0, **FALL)

def wall_jump():
    """The right foot pushes off what is behind, and the body unfolds away from it."""
    m = quick("WallJump", .56)
    m.at(0, hip=(0, -.10, -.12), hr=(22, 20, 6), ch=(34, 30, 4), hd=(0, 0, 0), fr=(-.08, -.42, .42, -78, -6), fl=(.10, .12, .40, -30, 8), al=(10, 24, 0, 96, 0, 0), ar=(-40, 30, 0, 80, 0, 0), cl=.6, cr=.6)
    m.at(.09, hip=(0, .05, .08), hr=(20, -8, 0), ch=(10, 8, 0), hd=(-10, 0, 0), fr=(-.07, -.66, .30, -88, -4), fl=(.10, .34, .60, -18, 4), al=(128, 24, 0, 40, 0, 0), ar=(-50, 34, 0, 40, 0, 0), cl=.3, cr=.3, sl=(18, 8), sr=(4, -6))
    m.at(.28, hip=(0, .03, .04), hr=(12, -6, 0), ch=(10, 6, 0), hd=(-2, 0, 0), fr=(-.08, -.54, .32, -74, -4), fl=(.10, .32, .50, -20, 6), al=(82, 48, 0, 36, 0, -6), ar=(-24, 50, 0, 38, 0, -6), cl=.2, cr=.2, sl=(12, 4), sr=(6, 0))
    return m.at(.56, **FALL)

def air_dash():
    """Flat through the air, one knee drawn up, one arm ahead and one swept back."""
    m = quick("AirDash", .47)
    go = dict(hip=(0, -.03, .06), hr=(52, -14, 8), ch=(62, 10, 4), hd=(14, 4, 0), fl=(.10, -.05, .50, -62, 6), fr=(-.08, -.66, .56, -96, -4), al=(128, 20, 0, 34, 0, 0), ar=(-38, 26, 0, 14, 0, -10), cl=.55, cr=.2, sl=(10, 16), sr=(0, -14))
    m.at(0, **{**go, "hr": (30, -4, 4), "ch": (38, 0, 2), "fl": (.11, .08, .46, -40, 6), "fr": (-.09, -.50, .36, -76, -4), "al": (60, 34, 0, 70, 0, 0), "ar": (-10, 40, 0, 50, 0, 0)})
    m.at(.07, **go).at(.30, **{**go, "hr": (46, -12, 6), "ch": (55, 9, 3), "fl": (.10, -.02, .48, -56, 6), "fr": (-.08, -.64, .52, -92, -4), "al": (116, 26, 0, 32, 0, -4), "ar": (-34, 32, 0, 18, 0, -10)})
    return m.at(.47, **{**FALL, "hr": (18, -2, 0), "ch": (22, 2, 0)})

# On the ground

def still_pose(hip=-.03): return dict(hip=(0, hip, 0), hr=(0, 0, 0), ch=(2, 0, 0), hd=(2, 0, 0), fl=(.11, .03, 0, 0, 10), fr=(-.11, -.05, 0, 0, -14), al=(2, 14, 0, 20, 0, 0), ar=(2, 14, 0, 20, 0, 0), cl=.3, cr=.3, sl=(0, 0), sr=(0, 0))
def land():
    """Deep into the knees at once, and up again over the front foot."""
    m = quick("Land", .55, soft=dict(hd=(3.2, .55)))
    m.at(0, hip=(0, -.06, 0), hr=(8, 0, 0), ch=(12, 0, 0), hd=(8, 0, 0), fl=(.13, .15, 0, 0, 12), fr=(-.13, -.16, 0, -24, -16), al=(8, 58, 0, 30, 0, -10), ar=(-4, 56, 0, 30, 0, -10), cl=.1, cr=.1, sl=(8, 0), sr=(8, 0))
    m.at(.09, hip=(0, -.37, -.05), hr=(28, 0, 0), ch=(42, 0, 0), hd=(18, 0, 0), fr=(-.13, -.16, 0, -34, -16), al=(-8, 34, 0, 34, 0, 8), ar=(-22, 34, 0, 36, 0, 8), sl=(-4, 0), sr=(-4, 0))
    m.at(.17, hip=(0, -.35, -.04), hr=(27, 0, 0), ch=(40, 0, 0), hd=(14, 0, 0), fl=(.13, .15, 0, 0, 12), fr=(-.13, -.16, 0, -32, -16), al=(4, 26, 0, 44, 0, 0), ar=(-8, 26, 0, 46, 0, 0))
    m.at(.38, hip=(0, -.10, 0), hr=(6, 0, 0), ch=(8, 0, 0), hd=(2, 0, 0), fl=(.13, .15, 0, 0, 12), fr=(-.13, -.16, 0, -12, -16), al=(6, 16, 0, 26, 0, 0), ar=(2, 16, 0, 26, 0, 0))
    return m.at(.55, **{**still_pose(), "fl": (.13, .15, 0, 0, 12), "fr": (-.13, -.16, 0, 0, -16)})
def stop():
    """Out of a run: the front foot braces, the body leans back against it and settles."""
    m = quick("Stop", .55, soft=dict(hd=(2.6, .5), al=(2.2, .5), ar=(2.2, .5)))
    m.at(0, hip=(0, -.10, -.06), hr=(-6, -6, 0), ch=(0, 4, 0), hd=(6, 0, 0), fl=(.11, .36, .0, 16, 10), fr=(-.11, -.14, 0, -24, -14), al=(20, 22, 0, 50, 0, 0), ar=(34, 22, 0, 56, 0, 0), cl=.4, cr=.4)
    m.at(.10, hip=(0, -.19, -.05), hr=(2, -4, 0), ch=(14, 4, 0), hd=(8, 0, 0), fl=(.11, .34, 0, 0, 10), fr=(-.11, -.14, 0, -26, -14), al=(34, 26, 0, 40, 0, 0), ar=(40, 26, 0, 44, 0, 0))
    m.at(.28, hip=(0, -.10, .03), hr=(4, 0, 0), ch=(8, 0, 0), hd=(2, 0, 0), fl=(.11, .26, 0, 0, 10), fr=(-.11, -.10, .02, -24, -14), al=(-6, 18, 0, 26, 0, 0), ar=(-4, 18, 0, 28, 0, 0))
    return m.at(.55, **{**still_pose(), "fl": (.11, .10, 0, 0, 10), "fr": (-.11, -.06, 0, 0, -14)})
def land_run():
    """The steps of a sprint, sunk deep into the first one."""
    m = quick("LandRun", TS)
    def at(t):
        p = dict(whole(sprint(t / TS))); d = ease(-.02, .06, t) * (1 - ease(.08, .36, t))
        p["hip"] = np.array(p["hip"]) + (0, -.17 * d, -.02 * d); p["hr"] = np.array(p["hr"]) + (9 * d, 0, 0); p["ch"] = np.array(p["ch"]) + (17 * d, 0, 0); p["hd"] = np.array(p["hd"]) + (8 * d, 0, 0)
        for k in ("al", "ar"): p[k] = np.array(mix(p[k], FALL[k], 1 - ease(0, .16, t))) + (0, 14 * d, 0, -20 * d, 0, 0)
        return p
    return take(m, at)

def roll(name, seconds, leap, out, hands):
    """Over the shoulder as small as can be, and out of it into a sprint. `leap`: how much of it is a dive ahead."""
    m = quick(name, seconds); S = sprinting(seconds)
    def at(t):
        u = t / seconds; s = whole(S(t)); go, tuck, up = ease(0, .16, u), ease(.10 if leap else -.15, .34, u) * (1 - ease(.62, .88, u)), ease(out, 1, u)
        a = (30 * go if leap else 60 * ease(-.3, .2, u)) + 330 * ease(.10 if leap else -.10, .86, u)
        high = (.90 if leap else .62) + (.34 - (.90 if leap else .62)) * ease(0, .36, u); high += (.60 - .34) * ease(.56, .84, u)
        hip = np.array([0, high - REST, .04 + .10 * go * (1 - tuck)]); R = q((1, 0, 0), a); base = np.array([0, high, hip[2]])
        def leg(sg, lay, tucked):
            f = mix(lay, tucked, tuck); v = rot(R, np.array([sg * .09, f[0], f[1]])) + base; pitch = -(a + f[2]); return [v[0], v[2], max(v[1], 0), pitch, sg * 6]
        # As seen from the hips: below, ahead, and how the toes point.
        p = dict(hip=hip, hr=(a, 0, 14 * tuck), ch=(a + 12 * go + 46 * tuck, 0, 20 * tuck), hd=(a - 20 * go * (1 - tuck) + 74 * tuck, 0, 10 * tuck), fl=leg(1, (-.72, -.10, 40), (-.30, .20, 10)), fr=leg(-1, (-.78, -.38, 62), (-.27, .24, 10)),
                 al=mix((138, 16, 0, 26, 0, -20), (74, 30, 30, 104, 0, 0), tuck), ar=mix((126, 20, 0, 34, 0, -20), (70, 34, 30, 110, 0, 0), tuck), cl=.2, cr=.2, sl=(12 * go, 12 * go), sr=(12 * go, 12 * go), gl=0, gr=0, el=BASE["el"], er=BASE["er"], hl=(0, 0, 0), hr_=(0, 0, 0))
        for k in ("hr", "ch", "hd"): s[k] = np.array(s[k], float) + (360, 0, 0)
        for k in ("fl", "fr"): s[k] = np.array(s[k], float) - (0, 0, 0, 360, 0)
        return {k: mix(p[k], s[k], up) for k in p}
    return take(m, at)

def slide_pose(w=0., v=0.):
    """Low on one hip, one leg far ahead and the other folded under it, a hand trailing on the ground."""
    return dict(hip=(-.03, -.845 + .006 * w, -.16), hr=(-42 + w, 16, 10), ch=(-26 + 1.5 * v, 4, 5), hd=(2 - v, -4, 0), fl=(.13, .74 + .006 * v, .015, 38, 8), fr=(.05, .26, .055, -8, -78), al=(58 + 4 * v, 38 + 3 * w, 0, 48 + 4 * w, 0, -6), ar=(-50, 30, 0, 24, 0, 0),
                hr_=(0, 0, 0), gl=0, gr=0, cl=.2, cr=.1, sl=(4, 6), sr=(4, -8), el=BASE["el"], er=BASE["er"], hl=(0, 0, 0))
def slide():
    return take(Move("Slide", .8, True), lambda t: slide_pose(C(t / .8), C(t / .8, .25) * .6 + .4 * C(t / .8, 0, 2)))
def slide_up():
    """Out of the slide over the front foot, straight into the steps."""
    m = quick("SlideUp", TS); S = sprinting(TS)
    def at(t):
        a, b = slide_pose(), whole(S(t)); k, late = ease(0, .30, t), ease(.02, .22, t); p = {n: mix(a[n], b[n], k) for n in a}
        for n in ("fl", "fr"): p[n] = mix(a[n], b[n], late)
        p["ch"] = np.array(p["ch"]) + (16 * math.sin(math.pi * k), 0, 0); return p
    return take(m, at)

def climb():
    """Hands on the edge, a foot against the wall, and over it with a push. The edge comes down as the body goes up."""
    T, TOP, HIGH = .60, .40, 2.3; m = quick("Climb", T); edge = lambda t: HIGH * max(1 - t / TOP, 0)
    m.at(0, hip=(0, -.02, -.04), hr=(4, 0, 0), ch=(0, 0, 0), hd=(-22, 0, 0), fl=(.10, .20, .42, -50, 6), fr=(-.10, -.10, .10, -58, -4), cl=.35, cr=.35, sl=(18, 6), sr=(18, 6), gl=1, gr=1)
    m.at(.12, hip=(0, .0, -.05), hr=(8, 0, 0), ch=(8, 0, 0), hd=(-16, 0, 0), fl=(.10, .16, .20, -56, 6), fr=(-.10, .18, .56, -46, -4))
    m.at(.24, hip=(0, -.02, -.02), hr=(20, 0, 0), ch=(30, 0, 0), hd=(-4, 0, 0), fl=(.12, .18, .66, -30, 10), fr=(-.10, .06, .18, -60, -4), sl=(10, 4), sr=(10, 4))
    m.at(.36, hip=(0, -.20, .06), hr=(34, 0, 0), ch=(44, 0, 0), hd=(6, 0, 0), fl=(.13, .36, .24, -6, 10), fr=(-.10, -.22, .22, -70, -4), sl=(2, 0), sr=(2, 0), cl=.1, cr=.1)
    m.at(.45, hip=(0, -.24, .08), hr=(30, 0, 0), ch=(36, 0, 0), hd=(4, 0, 0), fl=(.12, .22, .0, 0, 8), fr=(-.10, -.30, .26, -66, -4)).at(.60, hip=(0, -.1, .04), hr=(16, 0, 0), ch=(22, 0, 0), hd=(4, 0, 0), fl=(.08, -.3, .0, -40, 4), fr=(-.08, .1, .3, -30, -4))
    for s, side in ((1, "l"), (-1, "r")):
        for t in (0, .08, .16, .24, .32): m.hand(t, side, (s * .20, min(edge(t) + .02, 1.98), .33), pole=(s * .9, -.5, -.5))
        m.at(.30, **{"g" + side: 1}).at(.40, **{"g" + side: 0})
    m.at(0, al=(60, 24, 0, 50, 0, 0), ar=(60, 24, 0, 50, 0, 0)).at(.36, al=(-10, 26, 0, 30, 0, 20), ar=(-10, 26, 0, 30, 0, 20)).at(.6, al=(-30, 20, 0, 80, 0, 0), ar=(30, 20, 0, 80, 0, 0))
    return over(m, sprinting(T), lambda t: ease(.40, .58, t))

def wall():
    """Down a wall: both hands and one foot against it, and a look over the shoulder."""
    m = Move("Wall", .9, True)
    def at(t):
        w, v = C(t / .9), C(t / .9, .25); p = whole(dict(hip=(0, -.20 + .008 * w, -.16), hr=(4, 10, 0), ch=(8 + w, 4, 0), hd=(6, 46 + 2 * v, 0), fl=(.13, .15, .54 + .01 * w, -34, 14), fr=(-.10, .10, .14 - .01 * w, -52, -8), al=(96, 30, 0, 66, 0, 0), ar=(70, 34, 0, 70, 0, 0), cl=.0, cr=.0, sl=(8, 8), sr=(3, 8), gl=1, gr=1, el=(.9, -.6, -.3), er=(-.9, -.5, -.3)))
        W, P = BODY.trunk(p["hip"], p["hr"], p["ch"])
        for k, h in (("hl", (.24, 1.44 + .008 * w, .27)), ("hr_", (-.26, 1.16 - .008 * w, .27))): p[k] = rot(inv(W), np.array(h) - P) + BODY.at[BODY.i["Chest"]]
        return p
    return take(m, at)

def hang():
    """By one hand from a cable, the rest of the body trailing behind it."""
    m = Move("Hang", 1.6, True)
    def at(t):
        w, v = C(t / 1.6), C(t / 1.6, .2); p = whole(dict(hip=(-.05 + .012 * v, .0, -.17 + .02 * w), hr=(20 + 3 * w, -12, -4 + 2 * v), ch=(6 + 2 * w, -8, -8 + v), hd=(-4, 10, 4), fl=(.06, -.42 + .05 * w, .18, -66, 4), fr=(-.13, -.12 + .05 * v, .36, -48, -6), al=(170, 6, 0, 10, 0, 0), ar=(-6 + 6 * w, 30 + 4 * v, 0, 44, 0, -6), cl=.95, cr=.25, sl=(26, 0), sr=(-2, 0), gl=1, el=(1, .1, -.3)))
        W, P = BODY.trunk(p["hip"], p["hr"], p["ch"]); p["hl"] = rot(inv(W), np.array((.03, 1.985, .0)) - P) + BODY.at[BODY.i["Chest"]]; return p
    return take(m, at)

def dive():
    """Straight down, heel first, the other knee high and the arms thrown up."""
    m = Move("Dive", .5, True)
    def at(t):
        w, v = C(t / .5), C(t / .5, .25); return whole(dict(hip=(0, .03, 0), hr=(-4, -10, 0), ch=(14 + w, 10, 0), hd=(24, 0, 0), fl=(.09, .10, .0, -14, 4), fr=(-.10, .12, .52 + .008 * w, -40, -6), al=(-30 + 3 * v, 80 + 4 * w, 0, 50, 0, 10), ar=(-10 - 3 * v, 104 + 4 * v, 0, 56, 0, 10), cl=.5, cr=.5, sl=(14, -6), sr=(16, -6)))
    return take(m, at)

def grapple():
    """Pulled ahead by the right hand."""
    m = Move("Grapple", .9, True)
    def at(t):
        w, v = C(t / .9), C(t / .9, .25); return whole(dict(hip=(0, -.02, -.04), hr=(46 + 2 * w, 16, 0), ch=(44 + 2 * v, 26, 0), hd=(0, 4, 0), fl=(.11, -.04 + .03 * w, .46, -56, 6), fr=(-.08, -.66, .40 + .03 * v, -86, -4), al=(-30 + 4 * v, 30, 0, 36, 0, -8), ar=(138 + w, 2, 0, 8, 0, 0), cl=.2, cr=.95, sl=(0, -10), sr=(18, 18)))
    return take(m, at)

def wall_run():
    def pose(p): s = sprint(p); s.update(al=(20 + .3 * (s["al"][0]), 66, 0, 34, 0, -8), ar=(20 + .3 * (s["ar"][0]), 66, 0, 34, 0, -8), cl=.1, cr=.1); return s
    return steps("WallRun", TS, pose)

def all_moves():
    return [steps("Walk", 1.0, walk), steps("Run", .64, run), steps("Sprint", TS, sprint), steps("Crouch", .8, crouch), jump(), fall(), air_jump(), dash_jump(), wall_jump(), air_dash(), land(), stop(), land_run(), roll("Dash", .68, True, .66, None), slide(), slide_up(), climb(), wall(), hang(), dive(), grapple(), wall_run(), roll("Roll", .5, False, .62, None)]
SPEED = dict(Walk=1.5, Run=5., Sprint=8.8, Crouch=2.4)

if __name__ == "__main__":
    moves = all_moves()
    for m in moves: print(m.name, *check(BODY, m, SPEED.get(m.name, 8.8 if m.name in ("LandRun", "WallRun") else 0.)), sep="; ")
    write(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/anime_moves.glb"), BODY, moves)
