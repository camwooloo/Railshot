"""The lamplighter: python lamplighter.py [folder]. Our own design."""
import sys, os
from kiln import *
import lamplighter_head as H, lamplighter_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/lamplighter")
ROUGH = float(os.environ.get("ROUGH", 1))
# The palette, in the order of `AREAS` in hero.rs.
MAIN, SECOND, LINING, SCARF, TROUSERS, LEATHER, BOOTS, SKIN, HAIR, IRON, BRASS, EYE, PUPIL, FLAME, LIPS, CORE = range(16)

def arm(s, far, out=0., z=B.SZ): return (s * (B.SX + B.AX * far - B.AY * out), B.SY + B.AY * far + B.AX * out, z)
bones = [("Hips", None, (0, 1.0, 0)), ("Spine", "Hips", (0, 1.13, 0)), ("Chest", "Spine", (0, 1.28, -.005)), ("Neck", "Chest", (0, 1.545, -.025)), ("Head", "Neck", (0, 1.625, .010))]
for s, side in ((1, "Left"), (-1, "Right")):
    bones += [(side + "Shoulder", "Chest", (s * .06, 1.50, -.02)), (side + "UpperArm", side + "Shoulder", arm(s, 0)), (side + "LowerArm", side + "UpperArm", arm(s, B.UPPER)), (side + "Hand", side + "LowerArm", arm(s, .565)),
              (side + "Fingers", side + "Hand", arm(s, .692)), (side + "Grip", side + "Fingers", arm(s, .738)),
              (side + "UpperLeg", "Hips", (s * .100, .965, 0)), (side + "LowerLeg", side + "UpperLeg", (s * .114, .52, .004)), (side + "Foot", side + "LowerLeg", (s * .122, .085, -.014)), (side + "Toes", side + "Foot", (s * .130, .025, .100))]
springs = []; TAILS = []
def chain(name, parent, points, **k):
    last = parent
    for i, p in enumerate(points[:-1]): bones.append((f"{name}{i + 1}", last, p)); last = f"{name}{i + 1}"
    springs.append(dict(bones=[f"{name}{i + 1}" for i in range(len(points) - 1)], tip=[round(b - a, 4) for a, b in zip(points[-2], points[-1])], **k))
for name, a in (("TailFrontL", .62), ("TailSideL", 1.57), ("TailBackL", 2.62), ("TailFrontR", -.62), ("TailSideR", -1.57), ("TailBackR", -2.62)):
    q = [(round(.95 * w * math.sin(a), 4), y, round(.95 * d * math.cos(a) - .02, 4)) for y, w, d in ((1.02, .21, .17), (.80, .25, .205), (.58, .30, .25))]
    chain(name, "Hips", q, stiff=24., drag=5., gravity=.6, wind=.25, radius=.045); TAILS.append((name, a))
chain("ScarfEnd", "Chest", [(.03, 1.47, .17), (.05, 1.35, .215), (.06, 1.22, .215)], stiff=40., drag=6., gravity=.8, wind=.3, radius=.02)
chain("Lantern", "Chest", [(B.LX, 2.105, B.LZ), (B.LX, 1.905, B.LZ)], stiff=10., drag=2.0, gravity=1.0, wind=.15, radius=.0)

# Bones

def side(p): return p[:, 0] > 0
def torso(y):
    c, h = ramp(1.20, 1.34, y), ramp(1.17, 1.05, y); return {"Chest": c, "Spine": (1 - c) * (1 - h), "Hips": (1 - c) * h}
def both(k, left, w): return {"Left" + k: w * left, "Right" + k: w * ~left}
def add(*all):
    o = {}
    for d in all:
        for k, v in d.items(): o[k] = o.get(k, 0) + v
    return o
def limb(p): u, v = (np.abs(p[:, 0]) - B.SX) * B.AX + (p[:, 1] - B.SY) * B.AY, -(np.abs(p[:, 0]) - B.SX) * B.AY + (p[:, 1] - B.SY) * B.AX; return u, v
def coat_who(p):
    u, v = limb(p); y = p[:, 1]
    a = ramp(-.045, .085, u) * ramp(.175, .245, np.abs(p[:, 0]) + .10 * ramp(1.44, 1.56, y)) * ramp(1.10, 1.16, y + ramp(.34, .40, np.abs(p[:, 0]))); low = ramp(B.UPPER - .05, B.UPPER + .05, u)
    o = {k: v * (1 - a) for k, v in torso(y).items()}
    h = ramp(1.02, .84, y); lower = ramp(.88, .68, y); ang = np.arctan2(p[:, 0], p[:, 2] + .02); hips = o["Hips"]; o["Hips"] = hips * (1 - h)
    w = {n: np.exp(-((ang - t + np.pi) % (2 * np.pi) - np.pi) ** 2 / .22) * np.where((t > 0) == side(p), 1, .02) for n, t in TAILS}; total = sum(w.values())
    for n, k in w.items(): k = k / total * hips * h; o[n + "1"] = k * (1 - lower); o[n + "2"] = k * lower
    L = side(p); return add(o, both("Shoulder", L, a * .25 * (1 - low)), both("UpperArm", L, a * .75 * (1 - low)), both("LowerArm", L, a * low), )
def capes_who(p):
    u, _ = limb(p); a = .80 * ramp(-.10, .16, u) * ramp(.15, .30, np.abs(p[:, 0])); L = side(p)
    return add({k: v * (1 - a) for k, v in torso(np.maximum(p[:, 1], 1.30)).items()}, both("Shoulder", L, a * .35), both("UpperArm", L, a * .65))
def neck_who(p): k = ramp(1.56, 1.66, p[:, 1]); return {"Chest": 1 - k, "Neck": k * .7, "Head": k * .3}
def head_who(p): k = ramp(1.58, 1.665, p[:, 1]); c = ramp(1.56, 1.50, p[:, 1]); return {"Head": k, "Neck": (1 - k) * (1 - c), "Chest": (1 - k) * c}
def only(b): return lambda p: {b: np.ones(len(p))}
def scarf_who(p):
    e = ramp(1.50, 1.44, p[:, 1]) * (p[:, 2] > .08); l = ramp(1.40, 1.30, p[:, 1]); n = .5 * ramp(1.56, 1.64, p[:, 1])
    return {"Chest": (1 - e) * (1 - n), "Neck": (1 - e) * n, "ScarfEnd1": e * (1 - l), "ScarfEnd2": e * l}
def belt_who(p): return {"Hips": np.ones(len(p))}
def straps_who(p): return torso(p[:, 1])
def hand_who(p, hard=False):
    u, _ = limb(p); L = side(p); u = .56 + (u - .56) / 1.1; w_ = (p[:, 2] - B.SZ) / 1.1
    k = lambda a, b: (u > (a + b) / 2) * 1. if hard else ramp(a, b, u)
    h, f, g = k(.535, .590), k(.675, .705), k(.722, .750); thumb = (w_ > .058 + .22 * np.maximum(u - .66, 0)) & (u > .59) & (u < .735); f = np.where(thumb, 0, f)
    return add(both("LowerArm", L, 1 - h), both("Hand", L, h * (1 - f)), both("Fingers", L, h * f * (1 - g)), both("Grip", L, h * f * g))
def legs_who(p):
    y = p[:, 1]; L = ramp(-.035, .035, p[:, 0]); h = ramp(.88, 1.0, y); k = ramp(.58, .46, y)
    return {"Hips": h, "LeftUpperLeg": L * (1 - h) * (1 - k), "RightUpperLeg": (1 - L) * (1 - h) * (1 - k), "LeftLowerLeg": L * k * (1 - h), "RightLowerLeg": (1 - L) * k * (1 - h)}
def boots_who(p):
    L = side(p); f = ramp(.19, .09, p[:, 1]); t = ramp(.075, .125, p[:, 2]) * f
    return add(both("LowerLeg", L, 1 - f), both("Foot", L, f - t), both("Toes", L, t))
def iron_who(p):
    l = ((p[:, 1] < 2.108) & (np.hypot(p[:, 0] - B.LX, p[:, 2] - B.LZ) < .155) & (p[:, 0] > .2)) * 1.; return {"Chest": 1 - l, "Lantern1": l}
def brass_who(p):
    x = np.abs(p[:, 0]); y = p[:, 1]; hand = (x > .42) & (y > .6); foot = y < .4; buckle = (y > .95) & (y < 1.125) & (p[:, 2] > 0) & ~hand; rest = ~(hand | foot | buckle)
    o = add({k: v * hand for k, v in hand_who(p, True).items()}, {k: v * foot for k, v in boots_who(p).items()}, {"Hips": buckle * 1.})
    t = torso(np.where(p[:, 2] < -.1, 1.4, y)); return add(o, {k: v * rest for k, v in t.items()})

# Paint: area, tone, warmth, roughness

def plain(area):
    def f(p, n, m): return np.full(len(p), area), m["tone"], m["warm"], m["rough"] - .18 * m["edge"]
    return f
def value(f, p): return sampler(f)[1](p)
def line(x, wide): return ramp(wide, wide * .45, np.abs(x))
def coat_paint(p, n, m):
    a = np.full(len(p), MAIN); t, w = m["tone"].copy(), m["warm"].copy(); ang = np.arctan2(p[:, 0], p[:, 2] + .02); y = p[:, 1]
    out = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); u, v = limb(p); body = (np.abs(p[:, 0]) < .36) | (y < .95)
    inside = body & (out < -.1) & (y < 1.0); a[inside] = LINING; t[inside] -= .03
    hem = .575 + .016 * np.sin(ang * 3 + .5) + .012 * np.sin(ang * 7)
    # A broad border at the hem with two seams, mud below.
    b = y - hem; a[body & (out > -.1) & (b > .050) & (b < .056)] = SECOND; a[body & (out > -.1) & (b > .064) & (b < .068)] = SECOND
    t -= .05 * (b < .05) * body; mud = ramp(.16, .0, b + .10 * (clouds(p, .05, 8) - .5)) * body; w += .30 * mud; t += .05 * mud
    f = p[:, 0] + .050 - .05 * (y - 1.1); front = (p[:, 2] > .05) & (y > 1.1) & body; t -= .20 * line(f - .012, .0022) * front * (np.sin(y * 900) > -.2)
    return a, t, w, m["rough"] - .1 * m["edge"]
def capes_paint(p, n, m):
    a = np.full(len(p), MAIN); t = m["tone"].copy(); w = m["warm"]; ang = np.arctan2(p[:, 0], (p[:, 2] + .03) * 1.25)
    for k in (0, 1):
        edge = (1.235 if k == 0 else 1.365) + .020 * np.cos(ang) ** 2 + .010 * np.sin(ang * 5 + k) - .030 * np.abs(np.sin(ang)); b = p[:, 1] - edge
        d = value(B.under, p); mine = (d > .038 + .02 * k) if k else np.ones(len(p), bool)
        hit = mine & (b > -.01) & (b < .15) & (out_of(B.under, p, n) > -.2)
        a[hit & (b > .020) & (b < .0265)] = SECOND; t -= .22 * line(b - .012, .002) * hit * (np.sin(ang * 260) > -.1)
    a[(out_of(B.under, p, n) < -.2)] = LINING
    return a, t, w, m["rough"]
def out_of(f, p, n): return (unit(slope(sampler(f)[1], p, .003)) * n).sum(1)
def collar_paint(p, n, m):
    r = unit(np.stack([p[:, 0], 0 * p[:, 0], p[:, 2] + .024], 1)); inner = (r * n).sum(1) < -.35; a = np.where(inner, LINING, MAIN); edge = ramp(.20, .30, m["bend"]) * (p[:, 1] > 1.58); return np.where((edge > .6) & ~inner, SECOND, a), m["tone"], m["warm"], m["rough"]
def scarf_paint(p, n, m):
    y = p[:, 1]; t = m["tone"] + .05 * np.sin(y * 1100 + np.sin(p[:, 0] * 900)); a = np.full(len(p), SCARF); low = (p[:, 2] > .1) & (y < 1.5)
    for h in (1.262, 1.290, 1.375): a[low & (np.abs(y - h) < .0085)] = LINING
    t -= .12 * ((y < 1.246) & low) * (np.sin(p[:, 0] * 1100) > .2); return a, t, m["warm"], m["rough"] + .1
def trousers_paint(p, n, m):
    ang = np.arctan2(np.abs(p[:, 0]) - .112, p[:, 2]); s = np.sin(ang * 13); return np.full(len(p), TROUSERS), m["tone"] - .11 * ramp(.55, .85, s) + .07 * ramp(.95, .995, -s), m["warm"], m["rough"]
def cap_paint(p, n, m):
    t = m["tone"].copy(); x, y, z = p[:, 0] - H.HX - H.CX, p[:, 1] - H.HY - H.CY, p[:, 2] - H.HZ - H.CZ
    # Herringbone.
    k = np.abs(((x * 60) % 1) - .5) * 2; t += .035 * np.sin((z * 60 + y * 60 + k) * 6.28 * 2); a = np.full(len(p), BOOTS if 0 else MAIN)
    flame = (z > .121 - .0) & (np.abs(x + .003) < .013) & (np.abs(y - .012) < .030) & (m["bend"] > -.4); a[flame & (np.hypot(x - .003, y - .010) < .024)] = BRASS
    match = np.hypot(x - .113, z - .015) < .034; up = match & (value(H.cap, p) > -1) & (y > .046) & (x > .100); a[up] = TROUSERS; a[up & (y > .069)] = LINING
    return a, t - .08, m["warm"], m["rough"]
def beard_paint(p, n, m):
    x, y = np.abs(p[:, 0]), p[:, 1] - H.HY; tip = ramp(.085, .125, x) * (y < -.02) * (p[:, 2] > H.HZ + .03) + .8 * ramp(.03, .0, x) * ramp(-.075, -.06, y) * (p[:, 2] > H.HZ + .08) * (y < -.03)
    return np.full(len(p), HAIR), .5 + 1.5 * (m["tone"] - .5) + .02 - .05 * tip + .06 * (m["chance"] - .5), m["warm"] + .10 * tip, m["rough"]
def skin_paint(p, n, m):
    x, y, z = np.abs(p[:, 0] - H.HX), p[:, 1] - H.HY, p[:, 2] - H.HZ; g = lambda a, b, c, r: np.exp(-((x - a) ** 2 + (y - b) ** 2 + (z - c) ** 2) / r ** 2)
    t = m["tone"] + .02; red = .95 * g(0, -.036, .125, .024) + .55 * g(.056, -.020, .070, .026) + .7 * g(.095, -.01, -.01, .030) + .30 * g(.0335, -.016, .085, .014); w = m["warm"] + .42 * red; t -= .05 * red
    t -= .16 * g(.034, .006, .090, .020)
    # Grey where the beard is shaved, and freckles of age.
    chin = ramp(-.070, -.095, y) * (z > -.02) * (y > -.15); w -= .16 * chin; t -= .05 * chin; spots = ramp(.70, .78, clouds(p, .010, 21)) * (y > -.05); t -= .06 * spots; w += .06 * spots
    a = np.full(len(p), SKIN); a[(np.hypot(y + .088, x * .28) < .0075) & (z > .08)] = LIPS
    t += .10 * m["edge"] * 0; return a, t, w, m["rough"] - .15 * red
def eyes_paint(p, n, m):
    x, y, z = np.abs(p[:, 0]) - .0335, p[:, 1] - H.HY - .002, p[:, 2] - H.HZ; d = np.hypot(x + .0015, y + .0005); a = np.full(len(p), HAIR); a[d < .0072] = EYE; a[(d < .0030) | ((d > .0064) & (d < .0075))] = PUPIL
    t = np.full(len(p), .50); t += .30 * (d < .0066) * ramp(.002, -.005, y); glint = np.hypot(p[:, 0] - np.where(p[:, 0] > 0, .0335, -.0335) - .0022, y - .0030) < .0016; a[glint] = HAIR; t[glint] = .95; t[(d > .0075)] = .36
    return a, t, np.full(len(p), .45), np.full(len(p), .25)
def leather_paint(area, stitches=None):
    def f(p, n, m):
        t = m["tone"] + .06 * m["edge"]; scratch = ramp(.74, .80, clouds(p * [1, .25, 1], .006, 31)) * .10
        return np.full(len(p), area), t + scratch, m["warm"] + .10 * m["edge"], m["rough"] - .15 * m["edge"] + .2 * m["gap"]
    return f
def boots_paint(p, n, m):
    a, t, w, r = leather_paint(BOOTS)(p, n, m); sole = p[:, 1] < .037; t = t - .10 * sole; mud = ramp(.10, .0, p[:, 1] + .05 * (clouds(p, .03, 9) - .5)); return a, t + .10 * mud, w + .22 * mud, r + .15 * mud
def iron_paint(p, n, m):
    rust = ramp(.60, .74, clouds(p, .030, 41)) * (1 - m["edge"]); return np.full(len(p), IRON), m["tone"] + .10 * m["edge"] + .06 * rust, m["warm"] + .38 * rust, .46 + .3 * rust - .12 * m["edge"]
def brass_paint(p, n, m):
    a = np.full(len(p), BRASS); t, w, r = m["tone"] + .06 * m["edge"], m["warm"].copy(), .34 + .30 * m["gap"] + .12 * (m["chance"] - .5); old = ramp(.52, .72, clouds(p, .035, 51)) * (1 - m["edge"]) + .7 * m["gap"]; w -= .36 * old; t -= .10 * old; r += .18 * old
    # Dial of the gauge.
    x, y, z = p[:, 0] - B.TX + .035 + .092, p[:, 1] - B.TY - .045, p[:, 2] - B.TZ + .030; face = (x * x + y * y + z * z < .0262 ** 2) & (n[:, 0] < -.5); a[face] = HAIR; t[face] = .5; q = np.hypot(y, z); ang = np.arctan2(z, y); tick = face & (q > .017) & (np.sin(ang * 12) > .6); a[tick] = PUPIL
    a[face & (np.abs(z * .8 - y * .5) < .0016) & (y > -.004)] = LINING; return a, t, w, r
def flame_paint(p, n, m):
    y = p[:, 1] - B.LY + .012; h = ramp(-.055, .075, y); a = np.where(h + .15 * (m["chance"] - .5) < .42, CORE, FLAME); return a, .62 + .25 * (1 - h) + .2 * (m["chance"] - .5), np.full(len(p), .5), np.full(len(p), .9)

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
parts = [
    head(H.skull, (-.15, -.245, -.19), (.15, .19, .17), .0015, 7000, "skin", 1.0, skin_paint, head_who, rough=.62), head(H.eyes, (-.07, -.04, .03), (.07, .04, .1), .0015, 700, "skin", 1.5, eyes_paint, only("Head"), rough=.2),
    Part(B.coat, (-.75, .5, -.42), (.75, 1.66, .38), .0032, 15000, "cloth", 1.0, coat_paint, coat_who, rough=.84), Part(B.capes, (-.6, 1.10, -.36), (.6, 1.70, .36), .0024, 9000, "cloth", 1.0, capes_paint, capes_who, rough=.84),
    Part(B.collar, (-.2, 1.5, -.2), (.2, 1.7, .2), .0020, 3000, "cloth", 1.15, collar_paint, neck_who, rough=.84), Part(B.scarf, (-.2, 1.18, -.2), (.2, 1.7, .34), .0022, 5000, "cloth", 1.2, scarf_paint, scarf_who, rough=.9),
    Part(B.trousers, (-.26, .2, -.2), (.26, 1.12, .2), .0030, 4000, "cloth", .75, trousers_paint, legs_who, rough=.86), head(H.cap, (-.20, -.06, -.20), (.20, .22, .25), .0016, 6000, "cloth", 1.25, cap_paint, only("Head"), rough=.86),
    head(H.beard, (-.17, -.21, -.19), (.17, .1, .17), .0011, 15000, "skin", 1.1, beard_paint, only("Head"), rough=.75),
    Part(B.belt, (-.38, .9, -.32), (.38, 1.15, .32), .0020, 4500, "leather", 1.0, leather_paint(LEATHER), belt_who, rough=.55), Part(B.straps, (-.28, 1.05, -.40), (.28, 1.72, .40), .0018, 4000, "leather", 1.0, leather_paint(LEATHER), straps_who, rough=.55),
    Part(B.glove, (-.84, .75, -.17), (.84, 1.32, .16), .0018, 16000, "leather", 1.1, leather_paint(LEATHER), hand_who, rough=.55), Part(B.boots, (-.26, -.01, -.15), (.26, .38, .26), .0018, 9000, "leather", .9, boots_paint, boots_who, rough=.5),
    Part(B.iron, (-.10, 1.05, -.4), (.52, 2.17, .13), .0018, 16000, "metal", 1.0, iron_paint, iron_who, rough=.5), Part(B.brass, (-.82, 0, -.45), (.82, 1.57, .29), .0021, 17000, "metal", 1.1, brass_paint, brass_who, rough=.35),
    Part(B.flame, (.27, 1.8, -.13), (.4, 2.0, .0), .0015, 700, "glow", 1.0, flame_paint, only("Lantern1")),
]
if __name__ == "__main__":
    fire("lamplighter", parts, bones, springs, dict(skin=2048, cloth=2048, leather=2048, metal=2048, glow=256), OUT, ROUGH, os.environ.get("ONLY", "").split() or None,
         palette=dict(main="#273c40", second="#86683a", lining="#582826", scarf="#85571f", trousers="#4a4546", leather="#523626", boots="#382a23", skin="#a86d53", hair="#857f74", iron="#2b3035", brass="#93722c", eyes="#5fc7bd",
                      pupils="#16181c", flame="#35d6c0", lips="#9c5548", core="#d8fff2"),
         height=1.95, stance=7, reach=[1.55, 1.10, 1.60], arms=.26, room=[[-.90, 0, -.60], [.90, 2.20, .50]])
