"""The bellfounder: python bellfounder.py [folder]. Our own design."""
import sys, os
from flesh import *
import bellfounder_head as H, bellfounder_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 and "bellfounder.py" in sys.argv[0] else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/bellfounder")
R = Rig(B, (0, .990, -.005), (0, 1.110, .005), (0, 1.300, .000), (0, 1.640, -.010), (0, 1.740, .040), B.LEG, (.07, 0, .004))
TAILS = [(n + s, g * a) for n, a in (("Apron", .42), ("ApronSide", 1.25)) for s, g in (("L", 1), ("R", -1))]
for n, a in TAILS: R.chain(n, "Hips", [(w * math.sin(a), y, d * math.cos(a) + c) for y, w, d, c in ((.95, .31, .285, .002), (.66, .335, .31, -.005), (.35, .37, .345, -.005))], radius=.03, gravity=.8, drag=8.)
R.chain("Braid", "Head", H.ROPE[1:], stiff=40., drag=8., gravity=.8, wind=.1, radius=.035)
R.chain("Clapper", "Chest", ((0, 1.66, -.452), (0, 1.15, -.545)), stiff=14., drag=2.2, gravity=1., wind=0., radius=0.)

def hair_who(p):
    d = np.stack([np.linalg.norm(p - np.array(c), axis=1) for c in H.ROPE]); t = np.zeros(len(p)); best = np.full(len(p), 9.); P = np.array(H.ROPE)
    for i in range(5): v = P[i + 1] - P[i]; u = np.clip(((p - P[i]) @ v) / (v @ v), 0, 1); q = np.linalg.norm(p - P[i] - u[:, None] * v, axis=1); t = np.where(q < best, i + u, t); best = np.minimum(best, q)
    on = (t > .9) & (p[:, 1] < 1.80); o = {}; names = ["Head", "Braid1", "Braid2", "Braid3", "Braid4"]
    for i, n in enumerate(names): c = np.clip(1 - np.abs(np.clip(t, .9, 4.49) - .5 - i), 0, 1); o[n] = np.where(on, c, 1. * (i == 0))
    s = sum(o.values()); return {k: v / s for k, v in o.items()}
def rings_who(p): return {k: np.where(p[:, 1] > 1.74, 1. * (k == "Head"), v) for k, v in hair_who(np.minimum(p, [9, 1.72 + 9 * 0 + 9, 9])).items()}
def apron_who(p):
    y = p[:, 1]; h = ramp(.96, .84, y); o = {k: v * (1 - h) for k, v in R.torso(y).items()}; t = R.tails(p, TAILS, 0., .96, .62, .35); return add(o, {k: v * h / np.maximum(1 - t["Hips"], 1e-3) if k != "Hips" else v * 0 for k, v in t.items()}, {"Hips": h * (t["Hips"] > .999)})
def shirt_who(p): return R.top(p, chest=.24, outer=.09, pit=(-.20, -.135))
def straps_who(p):
    u = limb(B, p)[0]; a = (u > .22) & (np.abs(p[:, 0]) > .36) & (p[:, 1] > 1.08); return add({k: v * ~a for k, v in R.torso(p[:, 1]).items()}, both("UpperArm", side(p), a & (u < B.UPPER)), both("LowerArm", side(p), a & (u >= B.UPPER)))
def iron_who(p):
    u = limb(B, p)[0]; L = side(p); low = ~L; h = (u > .575) & L; el = (u < .385) & (limb(B, p)[1] > .055) & L; f = .565 + (u - B.WRIST) / B.HAND > .665; return {"Hips": low * 1., "LeftHand": (h & ~f) * 1., "LeftFingers": (h & f) * .5, "LeftLowerArm": (L & ~h) * 1., "LeftHand": (h & ~f) * 1. + (h & f) * .5}
def brass_who(p): return R.torso(p[:, 1])
def wood_who(p): return only("Chest")(p)

def shirt_paint(p, n, m):
    y = p[:, 1]; a = np.full(len(p), MAIN); t, w = m["tone"] - .10 * m["crease"], m["warm"].copy(); soot = ramp(.50, .72, clouds(p, .09, 7)); t -= .12 * soot; w -= .10 * soot; u = limb(B, p)[0]; sweat = np.exp(-((np.abs(p[:, 0]) - .30) ** 2 + (y - 1.45) ** 2) / .006); t -= .10 * sweat
    inner = (value(B.trunk, p) < .002) & (y > 1.5) & (n[:, 1] < .6); a[inner] = LINING; return a, t + .05 * m["edge"], w, m["rough"]
def arms_paint(p, n, m):
    x, y = p[:, 0], p[:, 1]; u, v = limb(B, p); w_ = p[:, 2] - B.SZ; t, w = m["tone"] + .02, m["warm"] + .10 * ramp(.28, .36, u) * ramp(.42, .34, u); burn = ramp(.60, .68, clouds(p, .035, 15)) * ramp(.30, .44, u); w += .16 * burn; t -= .05 * burn
    a = np.full(len(p), SKIN); ang = np.arctan2(w_, v)
    # A mark for each bell she has cast: rings around her right arm.
    for i in range(5): on = (x < 0) & (np.abs(u - .215 - .013 * i - .002 * np.sin(ang * 3 + i)) < .0030) & (np.cos(ang + .5 * i) > -.75 + .2 * i); a[on] = SECOND; t[on] += .06
    return a, t + .06 * (m["bend"] > .1), w, m["rough"] - .06
def chest_paint(p, n, m): return np.full(len(p), SKIN), m["tone"] + .01, m["warm"] + .16 * ramp(1.50, 1.60, p[:, 1]), m["rough"]
def apron_paint(p, n, m):
    a, t, w, r = leather_paint(LEATHER)(p, n, m); ang = np.arctan2(p[:, 0], p[:, 2]); o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); a[(o < -.2)] = LINING; y = p[:, 1]
    burnt = ramp(.10, .0, y - .36 - .10 * (clouds(p, .05, 8) - .3)); t -= .22 * burnt; splash = ramp(.70, .76, clouds(p, .022, 19)) * ramp(1.2, .8, y); t += .16 * splash; w += .10 * splash + .06 * ramp(.4, .7, clouds(p, .12, 3)); return a, t, w, r + .1 * burnt
def breeches_paint(p, n, m): return np.full(len(p), TROUSERS), m["tone"] + .03 * np.sin(np.arctan2(np.abs(p[:, 0]) - .16, p[:, 2]) * 16) * (p[:, 1] < .9), m["warm"], m["rough"]
def straps_paint(p, n, m):
    a, t, w, r = leather_paint(BOOTS)(p, n, m); arm = limb(B, p)[0] > .22; arm &= (np.abs(p[:, 0]) > .36) & (p[:, 1] > 1.08); a[arm] = SCARF; return a, t, w, r
def wood_paint(p, n, m):
    along_ = np.where(p[:, 1] > 1.74, p[:, 1] * 1., p[:, 0]); g = np.sin(along_ * 300 + 9 * clouds(p * [.5, .5, 1], .05, 3)); end = ramp(.325, .345, np.abs(p[:, 0])); return np.full(len(p), SCARF), m["tone"] + .05 * g + .08 * m["edge"] - .12 * end, m["warm"] - .04 * g, m["rough"] + .1
def boots_paint(p, n, m):
    a, t, w, r = leather_paint(BOOTS)(p, n, m); y = p[:, 1]; s = np.abs(p[:, 0]) - B.FX; band = (np.abs(y - .325 - .012) < .024) | (np.abs(y - .245) < .024); a[band & (m["bend"] > -.5) & (value(B.boots, p) < .01)] = LEATHER; toe = ramp(.155, .175, p[:, 2] + .25 * np.maximum(y - .06, 0)) * (y > .03); a[toe > .5] = IRON; r = r - .15 * (toe > .5)
    mud = ramp(.14, .0, y + .07 * (clouds(p, .03, 9) - .5)) * (toe < .5); return a, t + .08 * mud, w + .16 * mud, r + .15 * mud
def blued(p, n, m):
    a, t, w, r = iron_paint(p, n, m); arm = p[:, 1] > 1.0; u = limb(B, p)[0]; hot = np.where(arm, np.sin(u * 105) * .5 + .5, 0); w += np.where(arm, -.22 + .55 * hot * clouds(p, .05, 4), 0); return a, t, w, r - .1 * arm
def bell_paint(p, n, m):
    px, h, pz = (np.array(v) for v in zip(*[B.bell_space(*q) for q in p])); run = clouds(p * [1, .18, 1], .016, 5); old = np.clip(ramp(.42, .68, .55 * run + .45 * clouds(p, .07, 6)) * (1 - m["edge"]) + .8 * m["gap"] + .5 * m["crease"], 0, 1); ang = np.arctan2(px, -pz); near_ = np.exp(-((ang - B.crack(.2) - .05) / .30) ** 2) * ramp(.42, .25, h)
    a = np.full(len(p), BRASS); t = m["tone"] - .02 - .06 * old + .10 * m["edge"] - .22 * near_ * (1 - m["edge"]); return a, t, m["warm"] - .40 * old * (1 - near_) + .30 * near_, .34 + .30 * old
def heat_paint(p, n, m): c = clouds(p, .03, 9); return np.where(c > .5, CORE, FLAME), .55 + .35 * c, np.full(len(p), .5), np.full(len(p), .9)
def brass_paint(p, n, m):
    old = ramp(.52, .72, clouds(p, .030, 51)) * (1 - m["edge"]) + .7 * m["gap"]; return np.full(len(p), BRASS), m["tone"] + .06 * m["edge"] - .10 * old, m["warm"] - .25 * old, .34 + .30 * m["gap"] + .18 * old
def scar(p, n, m, x, y, z, a, t, w):
    X = (p[:, 0] - H.HX) / H.BIG; k = np.exp(-((X + .052 + .006 * np.sin(y * 90)) / .0065) ** 2) * ramp(-.064, -.045, y) * ramp(.024, .005, y) * (z > 0); shaved = (y > .0) & (z < .02) & (x > .07); return a, t + .07 * k, w + .22 * k
def hair_paint(p, n, m):
    x, y = np.abs(p[:, 0]) / H.BIG, (p[:, 1] - H.HY) / H.BIG; stub = (x + .25 * np.maximum(.02 - y, 0) > .060) & (y > -.06) & (p[:, 2] < H.HZ + .03); a = np.full(len(p), HAIR); t = .5 + 1.3 * (m["tone"] - .5) - .10 * m["crease"]; t = np.where(stub, t * .72, t); return a, t, m["warm"] + .06 * ramp(1.5, 1.25, p[:, 1]), m["rough"]
def shield_paint(p, n, m):
    a, t, w, r = iron_paint(p, n, m); q = np.array([B_space(*v) for v in (p - [H.HX, H.HY, H.HZ]) / H.BIG]); glass = (np.abs(q[:, 1] + .055) < .026) & (np.abs(q[:, 0]) < .066) & (m["bend"] < .05); a[glass] = PUPIL; t[glass] = .40 + .25 * ramp(.3, .8, n[glass, 1]); r = np.where(glass, .12, r); pin = (np.abs(q[:, 0]) > .114) & (np.hypot(q[:, 1], q[:, 2] + .004) < .018); a[pin] = BRASS; return a, t, w, r
B_space = H.shield_space

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
PALETTE = dict(main="#6b2d22", second="#22303c", lining="#4a2a20", scarf="#7b5a37", trousers="#3b3a40", leather="#4b3226", boots="#2e2320", skin="#b0765a", hair="#6b3018", iron="#3c444e", brass="#8a6a30", eyes="#7d8f4a", pupils="#14161a", flame="#ff7a18", lips="#8a4438", core="#ffe2b4")
parts = [
    head(H.skull, (-.15, -.262, -.19), (.15, .19, .17), .0016, 7000, "skin", 1.1, skin_coat(H.M, H, .6, .05, .03, scar), R.head, rough=.58), head(H.eyes, (-.09, -.04, .02), (.09, .06, .13), .0013, 1600, "skin", 1.5, eyes_coat(H.M, H, white=CORE), only("Head"), rough=.2),
    head(H.hair, (-.16, -.66, -.20), (.26, .20, .27), .0015, 17000, "skin", .95, hair_paint, hair_who, rough=.6), Part(B.arms, (-.76, .98, -.20), (.76, 1.66, .18), .0024, 7000, "skin", .7, arms_paint, lambda p: R.top(p, chest=.24, outer=.09, pit=(-.20, -.135)), rough=.55),
    Part(B.chest, (-.20, 1.36, -.05), (.20, 1.76, .30), .0024, 1500, "skin", .7, chest_paint, lambda p: R.top(p, chest=.30), rough=.58),
    Part(B.shirt, (-.68, .90, -.36), (.68, 1.80, .38), .0030, 17000, "cloth", 1.0, shirt_paint, shirt_who, rough=.86), Part(B.breeches, (-.34, .24, -.26), (.34, 1.14, .28), .0034, 4500, "cloth", .75, breeches_paint, R.legs, rough=.88),
    Part(B.apron, (-.44, .28, -.24), (.44, 1.54, .44), .0030, 11000, "leather", .9, apron_paint, apron_who, rough=.6), Part(B.straps, (-.68, .90, -.36), (.68, 1.80, .36), .0023, 11000, "leather", .9, straps_paint, straps_who, rough=.55),
    Part(B.glove, (-.92, .78, -.18), (.92, 1.30, .15), .0021, 15000, "leather", 1.0, leather_paint(LEATHER), R.hands, rough=.6), Part(B.boots, (-.30, -.01, -.16), (.30, .43, .30), .0022, 11000, "leather", .9, boots_paint, R.boots, rough=.5),
    Part(B.yoke, (-.37, 1.14, -.52), (.37, 1.90, -.24), .0024, 7000, "leather", .9, wood_paint, wood_who, rough=.7), head(H.cap, (-.15, -.14, -.19), (.15, .21, .16), .0017, 6000, "leather", 1.0, leather_paint(LEATHER), only("Head"), rough=.55),
    Part(B.bell, (-.31, 1.14, -.90), (.31, 1.80, -.20), .0026, 17000, "metal", .95, bell_paint, wood_who, rough=.4), Part(B.clapper, (-.06, 1.08, -.62), (.06, 1.68, -.38), .0024, 1800, "metal", .7, iron_paint, only("Clapper1"), rough=.5),
    Part(B.iron, (-.44, .56, -.17), (.92, 1.50, .17), .0020, 15000, "metal", 1.1, blued, iron_who, rough=.45), Part(B.bands, (-.36, 1.20, -.52), (.36, 1.88, -.24), .0019, 6000, "metal", .9, iron_paint, wood_who, rough=.5),
    Part(B.brass, (-.28, .90, .10), (.28, 1.50, .36), .0019, 6000, "metal", 1.1, brass_paint, brass_who, rough=.35), head(H.rings, (-.11, -.67, -.05), (.24, -.02, .25), .0013, 4500, "metal", 1.1, brass_paint, rings_who, rough=.3), head(H.shield, (-.17, -.06, -.16), (.17, .36, .30), .0017, 9000, "metal", 1.1, shield_paint, only("Head"), rough=.4),
    Part(B.heat, (-.10, 1.14, -.88), (.31, 1.66, -.40), .0024, 1200, "glow", 1.0, heat_paint, only("Chest"), rough=.9),
]
if __name__ == "__main__":
    fire("bellfounder", parts, R.bones, R.springs, dict(skin=2048, cloth=2048, leather=2048, metal=2048, glow=256), OUT, float(os.environ.get("ROUGH", 1)), os.environ.get("ONLY", "").split() or None, palette=PALETTE, height=2.06, heft=1.45, girth=1.45,
         slots=dict(head=["skull", "eyes", "hair", "rings"], hat=["cap", "shield"], back=["bell", "clapper", "heat", "yoke", "bands"]), crown=dict(at=[0, H.HY + .061, H.HZ - .004], size=[.0990, .1130]), rest=[0, 1.30, -.262], room=[[-1.15, 0, -.95], [1.15, 2.45, .95]])
