"""What anime characters do with their arms and chest in a fight: shots from either hand, throws, spells, wards and being hit. Our own movements.
python fight_moves.py [file.glb]. Scripts play them with {upper = true}, so that the legs go on walking. The feet stand still here."""
import os, sys
sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from motion import *
from anime_moves import BODY, quick

FEET = dict(fl=(.11, .13, 0, 0, 12), fr=(-.12, -.15, 0, 0, -20))
# Both hands up in front of the chest: what every one of them ends in.
L, R = (.15, 1.25, .27), (-.17, 1.28, .31)
DOWN_L, DOWN_R = (.75, -.75, -.1), (-.75, -.75, -.1)

def begin(name, seconds, **soft):
    m = quick(name, seconds, soft=soft or None); m.base.update(FEET); return m
def ready(m, t, k=1.):
    m.at(t, hip=(0, -.05, 0), hr=(2, -8, 0), ch=(5, -10, 0), hd=(1, 0, 0), cl=.35, cr=.35, sl=(1, 3), sr=(1, 4))
    return m.hand(t, "l", L, DOWN_L).hand(t, "r", R, DOWN_R)
def mirrored(m, name):
    """The same with left and right changed over."""
    o = begin(name, m.seconds, **m.soft); swap = dict(fl="fl", fr="fr", al="ar", ar="al", cl="cr", cr="cl", sl="sr", sr="sl", gl="gr", gr="gl")
    for k, keys in m.keys.items():
        for t, v in keys:
            v = np.array(v, float)
            if k in ("hr", "ch", "hd"): v = v * (1, -1, -1)
            if k == "hip": v = v * (-1, 1, 1)
            o.keys.setdefault(swap.get(k, k), []).append((t, v))
    o.world = [(t, "r" if s == "l" else "l", at * (-1, 1, 1), None if p is None else np.array(p) * (-1, 1, 1)) for t, s, at, p in m.world]
    return o

def shoot_right(name="ShootRight"):
    """The arm is out at once, for the shot leaves at the beginning. It kicks back over the wrist and comes to rest."""
    m = begin(name, .46)
    m.at(0, hip=(0, -.06, .02), hr=(4, 10, 0), ch=(8, 30, 0), hd=(2, 2, 0), cl=.55, cr=.05, sl=(0, -8), sr=(4, 16), ar=(4, 16, 0, 22, 0, -20)).hand(0, "r", (-.07, 1.43, .55), (-.6, -.8, 0)).hand(0, "l", (.20, 1.20, .13), DOWN_L)
    m.at(.05, hip=(0, -.05, -.02), hr=(0, 4, 0), ch=(-3, 12, 2), hd=(-2, 2, 0), cl=.55, cr=.2, sl=(0, -2), sr=(8, 2), ar=(4, 16, 0, 22, 0, -55)).hand(.05, "r", (-.13, 1.55, .36), (-.9, -.5, 0)).hand(.05, "l", (.17, 1.22, .18), DOWN_L)
    m.at(.20, ar=(4, 16, 0, 22, 0, -12)).hand(.20, "r", (-.15, 1.36, .37), DOWN_R).hand(.20, "l", (.14, 1.26, .28), DOWN_L).at(.20, hip=(0, -.05, 0), hr=(3, -2, 0), ch=(6, 3, 0), hd=(1, 0, 0), cl=.4, cr=.3)
    m.at(.46, ar=(4, 16, 0, 22, 0, 0))
    return ready(m, .46)
def shoot_left(): return mirrored(shoot_right(), "ShootLeft")

def throw():
    """Back over the shoulder, and out with the whole side of the body. It leaves the hand after 0.13 seconds."""
    m = begin("Throw", .66, hd=(3.4, .6))
    ready(m, 0)
    m.at(.08, hip=(0, -.06, -.05), hr=(-3, -26, 0), ch=(-10, -46, -4), hd=(-2, -4, 0), cl=.2, cr=.55, sl=(6, 10), sr=(10, -14)).hand(.08, "r", (-.36, 1.62, -.16), (-1, .1, -.5)).hand(.08, "l", (.10, 1.44, .44), (.8, -.5, .2))
    m.at(.14, hip=(0, -.07, .05), hr=(8, 14, 0), ch=(20, 36, 4), hd=(6, 2, 0), cl=.5, cr=.05, sl=(0, -10), sr=(6, 20)).hand(.14, "r", (-.06, 1.50, .55), (-1, .2, .1)).hand(.14, "l", (.27, 1.14, .02), (.8, -.3, -.8))
    m.at(.27, hip=(0, -.10, .07), hr=(12, 24, 0), ch=(30, 52, 6), hd=(8, 0, 0), cr=.2, sr=(-2, 14)).hand(.27, "r", (.20, 1.02, .38), (-.8, .3, .5)).hand(.27, "l", (.30, 1.10, -.10), (.8, -.2, -.9))
    m.at(.40, hip=(0, -.08, .04), hr=(8, 12, 0), ch=(18, 28, 3), hd=(4, 0, 0)).hand(.40, "r", (.06, 1.10, .36), (-.9, -.2, .2)).hand(.40, "l", (.22, 1.18, .10), DOWN_L)
    return ready(m, .66)
def call_down():
    """One arm up to the sky, a moment of stillness, and down with everything it holds."""
    m = begin("CallDown", .95, hd=(3., .6))
    ready(m, 0)
    m.at(.16, hip=(0, -.02, -.03), hr=(-4, -12, 0), ch=(-14, -20, -6), hd=(-14, 2, 0), cl=.1, cr=.0, sl=(2, 4), sr=(20, 4)).hand(.16, "r", (-.20, 1.88, .06), (-1, 0, -.2)).hand(.16, "l", (.30, 1.18, .24), (.9, -.5, -.3))
    m.at(.38, hip=(0, -.01, -.04), hr=(-5, -14, 0), ch=(-17, -24, -7), hd=(-16, 2, 0), cr=.35).hand(.38, "r", (-.19, 1.90, .03), (-1, 0, -.2)).hand(.38, "l", (.32, 1.20, .22), (.9, -.5, -.3))
    m.at(.50, hip=(0, -.13, .07), hr=(12, 10, 0), ch=(34, 26, 4), hd=(2, 0, 0), cl=.5, cr=.0, sl=(0, -8), sr=(-2, 16)).hand(.50, "r", (-.04, 1.10, .58), (-1, .1, .2)).hand(.50, "l", (.30, 1.08, -.08), (.8, -.2, -.9))
    m.at(.66, hip=(0, -.12, .06), hr=(11, 10, 0), ch=(30, 24, 4), hd=(2, 0, 0)).hand(.66, "r", (-.04, 1.08, .54), (-1, .1, .2)).hand(.66, "l", (.29, 1.09, -.06), (.8, -.2, -.9))
    return ready(m, .95)
def ward():
    """The arms cross in front of the chest and push a shield out of it."""
    m = begin("Ward", .70)
    ready(m, 0)
    m.at(.12, hip=(0, -.12, -.02), hr=(10, 0, 0), ch=(24, 0, 0), hd=(14, 0, 0), cl=.9, cr=.9, sl=(2, 16), sr=(2, 16)).hand(.12, "l", (-.11, 1.34, .25), (.8, -.6, .2)).hand(.12, "r", (.11, 1.29, .29), (-.8, -.6, .2))
    m.at(.24, hip=(0, -.02, .02), hr=(-3, 0, 0), ch=(-14, 0, 0), hd=(-6, 0, 0), cl=0, cr=0, sl=(8, -12), sr=(8, -12)).hand(.24, "l", (.53, 1.38, .18), (.3, -.9, -.4)).hand(.24, "r", (-.53, 1.38, .18), (-.3, -.9, -.4))
    m.at(.42, hip=(0, -.03, .01), hr=(-2, 0, 0), ch=(-10, 0, 0), hd=(-3, 0, 0), cl=.1, cr=.1).hand(.42, "l", (.49, 1.32, .20), (.3, -.9, -.4)).hand(.42, "r", (-.49, 1.32, .20), (-.3, -.9, -.4))
    return ready(m, .70)
def lift():
    """Something good is gathered low and raised on open hands."""
    m = begin("LiftUp", .95, hd=(2.6, .6))
    ready(m, 0)
    m.at(.18, hip=(0, -.14, 0), hr=(12, 0, 0), ch=(30, 0, 0), hd=(16, 0, 0), cl=.15, cr=.15, sl=(-4, 10), sr=(-4, 10)).hand(.18, "l", (.14, .96, .36), (.9, -.2, -.5)).hand(.18, "r", (-.14, .96, .36), (-.9, -.2, -.5))
    m.at(.44, hip=(0, -.03, .01), hr=(-4, 0, 0), ch=(-16, 0, 0), hd=(-16, 0, 0), cl=0, cr=0, sl=(14, 0), sr=(14, 0)).hand(.44, "l", (.32, 1.70, .26), (.8, -.6, 0)).hand(.44, "r", (-.32, 1.70, .26), (-.8, -.6, 0))
    m.at(.62, hip=(0, -.035, .01), hr=(-3, 0, 0), ch=(-13, 0, 0), hd=(-12, 0, 0)).hand(.62, "l", (.35, 1.70, .26), (.8, -.6, 0)).hand(.62, "r", (-.35, 1.70, .26), (-.8, -.6, 0))
    return ready(m, .95)
def flinch():
    """A blow to one shoulder: the body gives way at once, and the head comes after."""
    m = begin("Flinch", .38, hd=(4.2, .45))
    m.at(0, hip=(0, -.05, 0), hr=(0, -4, 0), ch=(0, -8, 0), hd=(0, 0, 0), cl=.4, cr=.4).hand(0, "l", L, DOWN_L).hand(0, "r", R, DOWN_R)
    m.at(.06, hip=(0, -.07, -.05), hr=(-7, -16, 3), ch=(-17, -38, 7), hd=(12, -10, 6), cl=.1, cr=.1, sl=(8, 6), sr=(10, -14)).hand(.06, "l", (.30, 1.26, .30), (.9, -.4, -.2)).hand(.06, "r", (-.42, 1.20, .08), (-.9, -.3, -.4))
    m.at(.16, hip=(0, -.08, -.03), hr=(2, -10, 1), ch=(4, -24, 3), hd=(4, 4, 2)).hand(.16, "l", (.20, 1.22, .30), DOWN_L).hand(.16, "r", (-.30, 1.18, .20), DOWN_R)
    return ready(m, .38)

def all_moves(): return [shoot_right(), shoot_left(), throw(), call_down(), ward(), lift(), flinch()]

if __name__ == "__main__":
    moves = all_moves()
    for m in moves: print(m.name, *check(BODY, m), sep="; ")
    write(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/fight_moves.glb"), BODY, moves)
