"""The kite flyer: python kiteflyer.py [folder]. Our own design."""
import sys, os
from flesh import *
import kiteflyer_head as H, kiteflyer_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 and "kiteflyer.py" in sys.argv[0] else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/kite-flyer")
R = Rig(B, (0, .930, -.004), (0, 1.030, .0), (0, 1.170, .002), (0, 1.440, -.012), (0, 1.510, .008), B.LEG, (.036, .0, .0))
def out_(g, a, r): c, s = math.cos(B.SWEEP), math.sin(B.SWEEP); u, v = r * math.cos(a), r * math.sin(a); return g * (B.PX + u * c), B.PY + v, B.PZ - u * s
for g, n in ((1, "L"), (-1, "R")):
    R.chain("WingTop" + n, "Chest", [out_(g, .89, r) for r in (.02, .34, .66)], stiff=95., drag=7., gravity=.05, wind=.35, radius=.0); R.chain("WingLow" + n, "Chest", [out_(g, -.70, r) for r in (.02, .30, .56)], stiff=80., drag=6., gravity=.05, wind=.4, radius=.0)
R.chain("ScarfL", "Chest", B.SCARF_L, stiff=13., drag=3.2, gravity=.6, wind=.9, radius=.0); R.chain("ScarfR", "Chest", B.SCARF_R, stiff=13., drag=3.0, gravity=.6, wind=.9, radius=.0); R.chain("Sash", "Hips", ((.125, 1.0, .10), (.120, .88, .118), (.11, .77, .125)), stiff=20., drag=4.5, gravity=.8, wind=.5, radius=.02)

def wing_who(p):
    u, v = np.array([B.wing_space(*q)[:2] for q in p]).T; a = np.arctan2(v, np.maximum(u, .02)); r = np.hypot(u, v); top = ramp(-.25, .30, a); far = ramp(.22, .44, r); near_ = ramp(.03, .12, r); L = side(p); o = {"Chest": 1 - near_}
    for g, n in ((L, "L"), (~L, "R")): o["WingTop" + n + "1"] = near_ * g * top * (1 - far); o["WingTop" + n + "2"] = near_ * g * top * far; o["WingLow" + n + "1"] = near_ * g * (1 - top) * (1 - far); o["WingLow" + n + "2"] = near_ * g * (1 - top) * far
    return o
def ribs_who(p): on = (np.abs(p[:, 0]) < .055) & (p[:, 2] > -.175); return {k: np.where(on, 1. * (k == "Chest"), w) for k, w in wing_who(p).items()}
def fittings_who(p):
    o = wing_who(p); front = p[:, 2] > -.10; hip = front & (p[:, 1] < 1.08); return add({k: w * ~front for k, w in o.items()}, {"Chest": (front & ~hip) * 1., "Hips": hip * 1.})
def scarf_who(p):
    y = p[:, 1]; L = side(p); on = (p[:, 2] < -.072) & (y < 1.47); k = ramp(1.455, 1.36, y) * on; n = ramp(1.43, 1.48, y) * .5; o = {"Chest": (1 - k) * (1 - n), "Neck": (1 - k) * n}
    for g, s, P in ((L, "ScarfL", B.SCARF_L), (~L, "ScarfR", B.SCARF_R)): a, b = ramp(P[1][1] + .06, P[1][1] - .06, y), ramp(P[2][1] + .06, P[2][1] - .06, y); o[s + "1"] = k * g * (1 - a); o[s + "2"] = k * g * a * (1 - b); o[s + "3"] = k * g * a * b
    return o
def sash_who(p): y = p[:, 1]; on = (p[:, 0] > .06) & (p[:, 2] > .07); k = ramp(.985, .955, y) * on; b = ramp(.91, .85, y); t = R.torso(y); return add({n: w * (1 - k) for n, w in t.items()}, {"Sash1": k * (1 - b), "Sash2": k * b})
def jacket_who(p): return R.top(p, chest=.150, outer=.075, pit=(-.150, -.100))
def wraps_who(p):
    L = side(p); leg = p[:, 1] < .5; u = limb(B, p)[0]; h = ramp(B.WRIST - .02, B.WRIST + .02, u); return add(both("LowerLeg", L, leg * 1.), both("LowerArm", L, ~leg * (1 - h)), both("Hand", L, ~leg * h))

def arms_paint(p, n, m): u = limb(B, p)[0]; return np.full(len(p), SKIN), m["tone"] + .02, m["warm"] + .10 * np.exp(-((u - B.UPPER) / .03) ** 2) + .10 * ramp(.62, .72, u), m["rough"]
def face_more(p, n, m, x, y, z, a, t, w):
    # A stroke of red below each eye, as he paints it on his kites.
    X = (p[:, 0] - H.HX) / H.BIG; b = (np.abs(y + .0235 + .10 * (x - .045)) < .0036 * np.sin(np.clip((x - .030) / .034, 0, 1) * np.pi) ** .6) & (z > .02) & (clouds(p, .004, 4) > .30); a[b] = SECOND; t[b] += .05; b = (np.hypot(X, y - .060) < .0052) & (z > .05); a[b] = SECOND; w += .10 * np.exp(-((x - .03) ** 2 + (y + .016) ** 2) / .0004); return a, t, w
def hair_paint(p, n, m): x, y, z = (p - [H.HX, H.HY, H.HZ]).T; tip = ramp(.125, .215, np.sqrt(x ** 2 + (y - .03) ** 2 + z ** 2)); return np.full(len(p), HAIR), .5 + 1.25 * (m["tone"] - .5) - .10 * m["crease"] + .24 * tip, m["warm"] + .10 * tip, m["rough"]
def border(p):
    a = np.abs(np.arctan2(p[:, 0], p[:, 2] + .004)); y = p[:, 1]; low = ramp(1.22, 1.00, y); edge = .30 + .30 * ramp(1.12, 1.44, y) + .55 * low; q = (a - edge) * .13; u, v = limb(B, p); c = np.arctan2(p[:, 2] - B.SZ, v); arm = (u > .10) & (B_sleeve(p) < .03); ang = np.arctan2(p[:, 0], p[:, 2] + .004); hem = 1.005 + .050 * ramp(1.2, .2, a) + .008 * np.sin(ang * 8)
    return arm, ~arm & ((q < .0175) & (p[:, 2] > -.02) | (y < hem + .025)) | arm & (u > .304 + .012 * np.sin(c * 2)), u
def B_sleeve(p): u, v = limb(B, p); return np.array([B.sleeve(a, b, c) for a, b, c in zip(u, v, p[:, 2] - B.SZ)])
def jacket_paint(p, n, m):
    y_ = p[:, 1]; arm, b, u = border(p); a = np.where(b, SECOND, MAIN); t, w = m["tone"] - .05 * m["crease"], m["warm"].copy(); ang = np.arctan2(p[:, 0], p[:, 2] + .004); o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); v = limb(B, p)[1]; c = np.arctan2(p[:, 2] - B.SZ, v); r = np.hypot(v, p[:, 2] - B.SZ); inner = np.where(arm, (n[:, 2] * (p[:, 2] - B.SZ) + (-n[:, 0] * np.sign(p[:, 0]) * B.AY + n[:, 1] * B.AX) * v) / np.maximum(r, 1e-6) < -.25, (o < -.2) & ((y_ < 1.39) | (np.abs(p[:, 0]) < .09)))
    # Clouds and birds, printed in white.
    y = p[:, 1]; s = np.where(arm, c * .09, ang * .15); h = np.where(arm, u, y); row = np.round(h * 15); f = np.abs((s * 9 + .5 * (row % 2)) % 1 - .5); wav = (np.abs(h * 15 - row + .12 - .30 * np.sin(np.pi * np.minimum(f / .36, 1))) < .085 * (1 - f / .38) + .012) & (f < .34); a[wav & ~b & ~inner] = HAIR; t[wav & ~b & ~inner] = .62; a[wav & ~b & ~inner] = LINING; a[inner & ~b] = LINING; t[inner & ~b] -= .10
    st = b & ~inner & (np.abs(np.sin(h * 210)) > .96) & (np.abs(np.sin(s * 110)) > .6); t[st] += .18; return a, t + .03 * m["edge"], w, m["rough"]
def trousers_paint(p, n, m): y = p[:, 1]; a = np.full(len(p), TROUSERS); dye = ramp(.58, .40, y + .05 * (clouds(p, .05, 7) - .5)); return a, m["tone"] - .16 * dye - .06 * m["crease"], m["warm"] - .30 * dye, m["rough"]
def cloth_paint(c):
    def f(p, n, m): return np.full(len(p), c), m["tone"] + .03 * np.sin(p[:, 1] * 900), m["warm"], m["rough"]
    return f
def wraps_paint(p, n, m): return np.full(len(p), LEATHER), m["tone"] - .08 * m["crease"] - .10 * ramp(.16, .08, p[:, 1]), m["warm"], m["rough"]
def shirt_paint(p, n, m): return np.full(len(p), TROUSERS), m["tone"] + .02, m["warm"], m["rough"]
def scarf_paint(p, n, m):
    y = p[:, 1]; a = np.full(len(p), SCARF); L = p[:, 0] > 0; end = np.where(L, .70, .86); tail = (p[:, 2] < -.14); band = tail & ((np.abs(y - end - .10) < .012) | (np.abs(y - end - .065) < .006) | (np.abs(y - end - .135) < .006)); a[band] = LINING; return a, m["tone"] - .05 * m["crease"], m["warm"] + .05 * (clouds(p, .07, 4) - .5), m["rough"]
def paper_paint(p, n, m):
    q = np.array([B.wing_space(*v) for v in p]); u, v = q[:, 0], q[:, 1]; r = np.hypot(u, v); k = np.array([B.wing_at(a, b) for a, b in zip(u, v)]); i, f, e = k[:, 0], k[:, 1], k[:, 2] - r; fiber = clouds(p * [1, 2.5, 1], .012, 6) - .5; a = np.full(len(p), LINING); t = m["tone"] + .05 + .05 * fiber - .05 * m["crease"]; w = m["warm"] + .10 * ramp(.5, .8, clouds(p, .08, 9)) + .12 * ramp(.35, .1, r)
    rough_ = .010 * (clouds(p, .012, 3) - .5); a[e + rough_ < .070] = SECOND; a[(e + rough_ < .100) & (e + rough_ > .082)] = MAIN
    # A swallow's eye in the upper field, a wave through the lower ones.
    c = np.hypot(u - .235, v - .235); a[c + rough_ < .066] = SECOND; a[(c + rough_ < .044)] = LINING; a[c + rough_ < .027] = PUPIL; wv = np.abs(r - .30 - .020 * np.sin(np.arctan2(v, u) * 14)) + rough_; a[(wv < .012) & (i >= 1.99)] = MAIN; wv = np.abs(r - .345 - .020 * np.sin(np.arctan2(v, u) * 14)) + rough_; a[(wv < .006) & (i >= 1.99)] = MAIN; return a, t, w, np.full(len(p), .86)
def ribs_paint(p, n, m): g = clouds(p * [.3, .3, .3], .012, 3) - .5; return np.full(len(p), LEATHER), m["tone"] + .08 * m["edge"] + .05 * g, m["warm"] + .16 + .08 * g, m["rough"] - .1
def reel_paint(p, n, m): a, t, w, r = ribs_paint(p, n, m); a[:] = IRON; return a, t, w, r
def straps_paint(p, n, m): return leather_paint(BOOTS)(p, n, m)
def boots_paint(p, n, m): a, t, w, r = leather_paint(BOOTS)(p, n, m); a[p[:, 1] < .018] = LEATHER; return a, t, w, r
def hat_paint(p, n, m):
    q = np.array([H.hat_space(*v) for v in p]); x, y, z = q.T; s = np.abs(x); a = np.full(len(p), LINING); t = m["tone"] + .06; top = .046 + .40 * np.maximum(s - .05, 0); brim = (np.abs(z) > .112 * np.sqrt(np.maximum(1 - (s / .172) ** 2, 0)) + .004) & (y < top + .004); a[brim & (y > top - .010)] = SECOND; line_ = ~brim & (np.sin(y * 480) > .35) & (np.abs(np.sin(x * 36)) > .22) & (np.sin(x * 900 + np.round(y * 76) * 40) > -.6); a[line_] = PUPIL; t[line_] = .72; sun = brim & (np.hypot(x + .0, y - .022) < .0155) & (z > 0); a[sun] = SECOND; return a, t, m["warm"] + .05, np.full(len(p), .86)
def wheel_paint(p, n, m): q = np.array([H.wheel_space(*v) for v in p]); k = np.floor((np.arctan2(q[:, 1], q[:, 0]) - .35) / (math.pi / 2)).astype(int) % 2; return np.where(k == 0, SECOND, MAIN), m["tone"] + .04, m["warm"], np.full(len(p), .8)
def brass_paint(p, n, m):
    old = ramp(.52, .72, clouds(p, .030, 51)) * (1 - m["edge"]) + .7 * m["gap"]; return np.full(len(p), BRASS), m["tone"] + .06 * m["edge"] - .10 * old, m["warm"] - .18 * old, .30 + .22 * old
def glow_paint(p, n, m): mark = np.sin(p[:, 1] * 420) * np.sin((p[:, 0] + p[:, 2]) * 260) > .35; return np.where(mark, FLAME, CORE), .56 + .1 * mark, np.full(len(p), .5), np.full(len(p), .9)

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
PALETTE = dict(main="#3f83a8", second="#c8432b", lining="#e2d5b8", scarf="#d4552c", trousers="#d6cdbb", leather="#9c7c4c", boots="#3a3238", skin="#a56f4c", hair="#2a2733", iron="#7a4a2c", brass="#b08a3e", eyes="#5b7f4a", pupils="#1b1c22", flame="#36c6ff", lips="#9c5444", core="#e6fbff")
parts = [
    head(H.skull, (-.12, -.165, -.14), (.12, .15, .13), .0014, 7000, "skin", 1.2, skin_coat(H.M, H, .55, .04, .03, face_more), R.head, rough=.55), head(H.eyes, (-.08, -.03, .02), (.08, .055, .12), .0012, 1600, "skin", 1.5, eyes_coat(H.M, H, .0084, white=CORE), only("Head"), rough=.2),
    head(H.hair, (-.28, -.13, -.33), (.19, .29, .15), .0016, 17000, "skin", 1.0, hair_paint, only("Head"), rough=.6), Part(B.arms, (-.52, .93, -.09), (.52, 1.42, .07), .0021, 3500, "skin", .7, arms_paint, lambda p: R.top(p, chest=.15, outer=.075), rough=.55), Part(B.hands, (-.68, .74, -.12), (.68, 1.03, .11), .0014, 12000, "skin", 1.0, arms_paint, R.hands, rough=.55), Part(B.chest, (-.14, 1.26, -.13), (.14, 1.55, .13), .0020, 2000, "skin", .7, arms_paint, lambda p: R.torso(p[:, 1]), rough=.55),
    Part(B.jacket, (-.48, .96, -.20), (.48, 1.50, .22), .0023, 20000, "cloth", 1.1, jacket_paint, jacket_who, rough=.82), Part(B.shirt, (-.19, .98, -.14), (.19, 1.40, .15), .0021, 4500, "cloth", .8, shirt_paint, lambda p: R.torso(p[:, 1]), rough=.85), Part(B.trousers, (-.29, .31, -.20), (.29, 1.05, .20), .0026, 9000, "cloth", .85, trousers_paint, R.legs, rough=.85),
    Part(B.wraps, (-.50, .07, -.10), (.50, 1.14, .09), .0019, 9000, "cloth", 1.0, wraps_paint, wraps_who, rough=.85), Part(B.sash, (-.20, .71, -.17), (.20, 1.08, .18), .0021, 6000, "cloth", .9, cloth_paint(SECOND), sash_who, rough=.8), Part(B.scarf, (-.15, .66, -.39), (.15, 1.56, .13), .0021, 11000, "cloth", 1.0, scarf_paint, scarf_who, rough=.8),
    Part(B.paper, (-.54, .55, -.62), (.54, 1.98, -.08), .0021, 16000, "cloth", .95, paper_paint, wing_who, rough=.85), head(H.hat, (-.20, .04, -.18), (.22, .29, .17), .0016, 6000, "cloth", 1.1, hat_paint, only("Head"), rough=.85), head(H.wheel, (-.02, .11, .02), (.22, .33, .21), .0013, 4500, "cloth", 1.1, wheel_paint, only("Head"), rough=.8),
    Part(B.straps, (-.20, 1.02, -.18), (.20, 1.46, .18), .0018, 6000, "leather", 1.0, straps_paint, lambda p: R.torso(p[:, 1]), rough=.5), Part(B.boots, (-.17, -.01, -.09), (.17, .17, .21), .0016, 9000, "leather", 1.1, boots_paint, R.boots, rough=.5), Part(B.ribs, (-.56, .54, -.64), (.56, 2.0, -.08), .0018, 12000, "leather", 1.0, ribs_paint, ribs_who, rough=.5), Part(B.reel, (-.30, .88, -.06), (-.12, 1.03, .12), .0014, 4000, "leather", 1.2, reel_paint, only("Hips"), rough=.5),
    Part(B.fittings, (-.57, .53, -.65), (.57, 2.01, .18), .0014, 9000, "metal", 1.1, brass_paint, fittings_who, rough=.3), head(H.pin, (-.11, -.08, -.04), (.17, .29, .17), .0012, 3000, "metal", 1.1, brass_paint, only("Head"), rough=.3),
    Part(B.charms, (-.54, .42, -.62), (.54, 1.68, -.10), .0013, 3000, "glow", 1.0, glow_paint, wing_who, rough=.9), Part(B.thread, (-.23, .90, -.03), (-.15, 1.01, .09), .0013, 1200, "glow", 1.0, glow_paint, only("Hips"), rough=.9),
]
if __name__ == "__main__":
    fire("kite-flyer", parts, R.bones, R.springs, dict(skin=2048, cloth=2048, leather=1024, metal=1024, glow=256), OUT, float(os.environ.get("ROUGH", 1)), os.environ.get("ONLY", "").split() or None, palette=PALETTE, height=1.74, heft=.15, girth=.72,
         slots=dict(head=["skull", "eyes", "hair"], hat=["hat", "wheel", "pin"], back=["paper", "ribs", "charms"]), crown=dict(at=[0, H.HY + .070, H.HZ - .016], size=[.0830, .0990]), rest=[0, 1.24, -.118], room=[[-1.15, 0, -.95], [1.15, 2.20, .95]])
