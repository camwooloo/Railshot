"""The tailor: python tailor.py [folder]. Our own design."""
import sys, os
from flesh import *
import tailor_head as H, tailor_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 and "tailor.py" in sys.argv[0] else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/tailor")
R = Rig(B, (0, 1.180, -.004), (0, 1.290, .0), (0, 1.460, .004), (0, 1.850, -.004), (0, 1.945, .004), B.LEG, (.040, .004, .0))
TAILS = [("HoopF", 0.), ("HoopFL", 1.05), ("HoopBL", 2.10), ("HoopB", math.pi), ("HoopBR", -2.10), ("HoopFR", -1.05)]
for n, a in TAILS: R.chain(n, "Hips", [(w * math.sin(a), y, d * math.cos(a) + c) for y, w, d, c in ((1.15, .165, .15, -.008), (.80, .316, .296, -.018), (.42, .400, .380, -.027))], stiff=46., drag=7., gravity=.5, wind=.2, radius=.02)
for g, n in ((1, "TapeL"), (-1, "TapeR")): R.chain(n, "Chest", [(g * p[0], p[1], B.ahead(B.HOOPS, p[0], p[1]) + .040) for p in (B.TAPE[1:] if g > 0 else ((.100, 1.64), (.095, 1.50), (.10, 1.34)))], stiff=18., drag=4., gravity=.8, wind=.4, radius=.015)
R.chain("Cloth", "Chest", ((.155, 1.48, -.25), (.165, 1.20, -.27), (.180, .90, -.28)), stiff=18., drag=4.5, gravity=.7, wind=.5, radius=.0); R.chain("Thread", "Chest", B.LT, stiff=8., drag=2.5, gravity=.8, wind=.6, radius=0.)

def hoop_who(p): t = R.tails(p, TAILS, -.01, 1.18, .72, .30); return t
def coat_who(p):
    t = hoop_who(p); h = 1 - t.pop("Hips"); u, v = limb(B, p); arm = ramp(.10, .20, u) * np.maximum(ramp(-.10, -.06, v), ramp(.32, .38, u) * ramp(-.22, -.17, v)); h = h * (1 - arm); return add({k: w * (1 - h) for k, w in R.top(p, chest=.165, outer=.06, pit=(-.10, -.06)).items()}, {k: w * (1 - arm) for k, w in t.items()})
def waist_who(p): h = ramp(1.17, 1.13, p[:, 1]); t = hoop_who(p); return add({k: v * (1 - h) for k, v in R.torso(p[:, 1]).items()}, {k: v * h for k, v in t.items()})
def wood_who(p):
    u, v = limb(B, p); L = side(p); y = p[:, 1]; arm = (np.abs(p[:, 0]) > .14) & (y > .95) & (np.abs(v) < .07); neck = (np.abs(p[:, 0]) < .08) & (y > 1.80); leg = ~(arm | neck); n = ramp(1.90, 1.92, y); low = (u > B.UPPER - .002) * 1.; h = (u > B.WRIST - .016) * 1.; k = (y < .612) * 1.
    return add({"Neck": neck * (1 - n), "Head": neck * n}, both("UpperArm", L, arm * (1 - low)), both("LowerArm", L, arm * low * (1 - h)), both("Hand", L, arm * h), both("UpperLeg", L, leg * (1 - k)), both("LowerLeg", L, leg * k))
def tape_who(p):
    y = p[:, 1]; L = side(p); hang = ramp(1.66, 1.58, y) * (p[:, 2] > .05); n = ramp(1.78, 1.83, y) * .6; o = {"Chest": (1 - hang) * (1 - n), "Neck": (1 - hang) * n}; a, b = ramp(1.52, 1.40, y), ramp(1.33, 1.19, y); k = ramp(1.56, 1.44, y)
    return add(o, {"TapeL1": hang * L * (1 - a), "TapeL2": hang * L * a * (1 - b), "TapeL3": hang * L * a * b, "TapeR1": hang * ~L * (1 - k), "TapeR2": hang * ~L * k})
def brass_who(p):
    u, v = limb(B, p); y = p[:, 1]; L = side(p); wrist = (u > .70) & (np.abs(v) < .14) & (np.abs(p[:, 0]) > .4); pin = (p[:, 0] < -.145) & (y > 1.6); hoop = y < 1.09; rest = ~(wrist | pin | hoop); t = R.torso(y); return add({k: w * rest for k, w in t.items()}, both("LowerArm", L, wrist * 1.), {"RightShoulder": pin * .6, "Chest": pin * .4}, {k: w * hoop for k, w in hoop_who(p).items()})
def bolts_who(p): y = p[:, 1]; on = (p[:, 2] < B.RZ - .045) & (np.abs(p[:, 0] - .165) < .125) & (y < 1.50); k = ramp(1.50, 1.38, y) * on; b = ramp(1.28, 1.12, y); return {"Chest": 1 - k, "Cloth1": k * (1 - b), "Cloth2": k * b}
def loose_who(p): y = p[:, 1]; a, b = ramp(.97, .83, y), ramp(.81, .67, y); return {"Thread1": 1 - a, "Thread2": a * (1 - b), "Thread3": a * b}

def linen(p, n, m):
    weave = np.sin(p[:, 1] * 1500) * np.sin(np.arctan2(p[:, 0], p[:, 2]) * 420); t, w = m["tone"] + .025 * weave, m["warm"] + .05 * (clouds(p, .06, 3) - .5); old = ramp(.60, .75, clouds(p, .05, 23)); return np.full(len(p), SKIN), t - .07 * old, w + .12 * old, m["rough"]
def face_paint(p, n, m):
    a, t, w, r = linen(p, n, m); x, y = p[:, 0], p[:, 1] - H.HY; s = np.abs(x) - .0340; f = p[:, 2] > H.HZ + .03; k = y - .0030; chalk = clouds(p, .003, 4) > .34
    on = f & chalk & (np.maximum(np.abs(s), np.abs(k)) < .0165) & ((np.abs(s - k) < .0036) | (np.abs(s + k) < .0036)); a[on] = HAIR; t[on] = .62; line_ = f & chalk & (np.abs(y + .052 + .010 * np.cos(x * 60)) < .0016) & (np.abs(x) < .030) & (np.sin(x * 620) > -.2); a[line_] = HAIR; t[line_] = .58; return a, t, w, r
def form_paint(p, n, m):
    a, t, w, r = linen(p, n, m); ang = np.arctan2(p[:, 0], p[:, 2]); return a, t, w, r
def wood_paint(p, n, m):
    g = clouds(p * [1, .10, 1], .006, 3); ring_ = ramp(.02, -.12, m["bend"]); return np.full(len(p), TROUSERS), m["tone"] + .16 * (g - .5) + .08 * m["edge"] - .14 * ring_, m["warm"] + .08 * (clouds(p * [1, .1, 1], .012, 8) - .5), m["rough"] - .1 * m["edge"]
def coat_paint(p, n, m):
    x, y = p[:, 0], p[:, 1]; a = np.full(len(p), MAIN); ang = np.arctan2(x, p[:, 2] + .006); u, v = limb(B, p); arm = (u > .10) & (v > -.09) & (x > 0); o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); a[~arm & (o < -.15)] = LINING; t, w = m["tone"] - .03 * m["crease"], m["warm"].copy()
    b = np.abs(ang); edge = .10 + .18 * ramp(1.38, 1.66, y) + 2.05 * ramp(1.24, .95, y) ** .7 + .22 * ramp(.95, .4, y); q = (b - edge) * .16
    # Thread that holds it together until it is sewn: long pale stitches, and chalk.
    stitch = np.zeros(len(p), bool); dash = np.sin(y * 330) > -.35; stitch |= (np.abs(q - .016) < .0019) & dash & (y < 1.34) & (o > 0); stitch |= (np.abs(np.abs(x) - .070 - .03 * (1.5 - y)) < .0017) & dash & (p[:, 2] < 0) & (y > 1.2) & (o > 0) & ~arm; c = np.arctan2(p[:, 2] - B.SZ, v); stitch |= arm & (np.abs(c - 1.0) < .035) & (np.sin(u * 330) > -.35); stitch |= arm & (np.abs(u - .075) < .0018) & (np.sin(c * 14) > -.35)
    a[stitch] = HAIR; t[stitch] = .60; lap = (np.abs(q - .03) < .05) & (y > 1.36) & (y < 1.80) & (value(lambda_coat, p) > -9) & (q > -.004) & (q < .014 + .058 * ramp(1.36, 1.64, y) + .02) & (p[:, 2] > .05) & (o > 0) & (y > 1.40); a[lap & ~stitch] = SECOND; cuff = arm & (u > .604); a[cuff] = SECOND; r = np.hypot(v, p[:, 2] - B.SZ); inner = ((n[:, 2] * (p[:, 2] - B.SZ) + (-n[:, 0] * B.AY + n[:, 1] * B.AX) * v) / np.maximum(r, 1e-6) < -.3) & (u > .60) & arm; a[inner] = LINING; return a, t + .03 * m["edge"], w, m["rough"]
lambda_coat = B.trunk
def ribbons_paint(p, n, m): a = np.where(p[:, 1] > 1.195, LINING, LEATHER); return a, m["tone"] + .04 * np.sin(p[:, 1] * 1100), m["warm"], m["rough"]
def tape_paint(p, n, m):
    y = p[:, 1]; a = np.full(len(p), SCARF); s = np.abs(p[:, 0]); tick = (np.sin(y * 628) > .72); edge_ = clouds(p, .5, 1) * 0; a[tick & (m["bend"] > -1) & (np.sin(y * 62.8) > -.2)] = PUPIL; num = (np.sin(y * 125) > .8) & (clouds(p, .004, 8) > .5); a[num] = BOOTS; return a, m["tone"] + .06, m["warm"], m["rough"]
def cushion_paint(p, n, m): return np.full(len(p), BOOTS), m["tone"] - .10 * m["crease"] + .05 * (clouds(p, .008, 3) - .5), m["warm"], m["rough"]
def crown_paint(p, n, m): y = p[:, 1] - H.HY - .088; a = np.where((y < .010) & (m["bend"] > -9) & (np.hypot(p[:, 0], p[:, 2] - H.HZ + .016) > .084) & (y < .006), MAIN, BOOTS); return a, m["tone"] - .12 * m["crease"] + .05 * (clouds(p, .008, 3) - .5), m["warm"], m["rough"]
def boots_paint(p, n, m):
    a = np.full(len(p), IRON); t, w = m["tone"] + .05 * m["edge"], m["warm"] + .03; y = p[:, 1]; up = y > .115 + .5 * np.maximum(.03 - p[:, 2], 0) * 0 + .35 * p[:, 2]; a[up] = HAIR; t[up] = t[up] * .78; button = m["bend"] > .25; a[button & up & (p[:, 2] > -.0)] = IRON; return a, t, w, m["rough"] - .12 * ~up
def bolts_paint(p, n, m):
    i = np.array([np.argmin([math.hypot(*(B.bolt_space(k, *v)[j] for j in (0, 2))) for k in range(3)]) for v in p]); loose_ = bolts_who(p)["Chest"] < .9; i[loose_] = 2; a = np.array([SECOND, LINING, SCARF])[i]; t = m["tone"].copy(); y = p[:, 1]; x = p[:, 0]; stripe = (i == 0) & (np.sin(y * 110) > .6); a[stripe] = HAIR; dot = (i == 1) & (np.hypot((np.arctan2(x, p[:, 2] - B.RZ) * 3) % 1 - .5, (y * 22) % 1 - .5) < .22); a[dot] = BRASS; hem = loose_ & (y < .935); a[hem] = MAIN; return a, t, m["warm"], m["rough"]
def square_paint(p, n, m):
    a, t, w, r = wood_paint(p, n, m); a[:] = SCARF; sq = p[:, 2] > B.RZ - .02; mark = sq & (np.sin((p[:, 1] * math.cos(.3) - p[:, 0] * math.sin(.3)) * 314) > .8) & (clouds(p, .01, 1) > .2); a[mark] = PUPIL; a[~sq] = TROUSERS; return a, t - .05, w, r
def glow_paint(p, n, m): s = np.sin(p[:, 0] * 960); return np.where(s > .2, CORE, FLAME), .55 + .15 * s, np.full(len(p), .5), np.full(len(p), .9)
def brass_paint(p, n, m):
    old = ramp(.52, .72, clouds(p, .030, 51)) * (1 - m["edge"]) + .7 * m["gap"]; return np.full(len(p), BRASS), m["tone"] + .06 * m["edge"] - .10 * old, m["warm"] - .18 * old, .30 + .25 * old
def pins_paint(p, n, m):
    a, t, w, r = brass_paint(p, n, m); d = np.linalg.norm(p - [H.HX, H.HY + .13, H.HZ - .03], axis=1); pearl = (d > .11) & (np.sin(np.arctan2(p[:, 0], -(p[:, 2] - H.HZ + .016)) / .42 * math.pi + .0) ** 2 < .25) & (np.round(np.arctan2(p[:, 0], -(p[:, 2] - H.HZ + .016)) / .42).astype(int) % 2 == 0); a[pearl] = HAIR; t[pearl] = t[pearl] * .9; return a, t, w, r

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
PALETTE = dict(main="#22304a", second="#33667a", lining="#8a2638", scarf="#c09a3e", trousers="#6e4526", leather="#a99a80", boots="#9c2c2a", skin="#b39a76", hair="#d8d2c2", iron="#26262b", brass="#a27c33", eyes="#d8d2c2", pupils="#17181d", flame="#ff3f8f", lips="#8a2638", core="#ffc2dc")
parts = [
    head(H.skull, (-.11, -.155, -.12), (.11, .14, .12), .0014, 6000, "skin", 1.2, face_paint, only("Head"), rough=.85), Part(B.form, (-.20, .93, -.17), (.20, 1.97, .18), .0024, 5000, "skin", 1.0, form_paint, lambda p: add({k: v * (1 - ramp(1.84, 1.88, p[:, 1])) for k, v in R.torso(p[:, 1]).items()}, {"Neck": ramp(1.84, 1.88, p[:, 1])}), rough=.85),
    Part(B.coat, (-.48, .32, -.48), (.66, 1.99, .46), .0025, 22000, "cloth", 1.05, coat_paint, coat_who, rough=.8), Part(B.ribbons, (-.42, .50, -.42), (.42, 1.32, .40), .0021, 8000, "cloth", .8, ribbons_paint, waist_who, rough=.8), Part(B.tape, (-.16, .98, -.16), (.16, 1.86, .30), .0015, 5000, "cloth", 1.3, tape_paint, tape_who, rough=.8),
    Part(B.cushion, (.55, 1.10, -.07), (.72, 1.25, .05), .0013, 1500, "cloth", 1.2, cushion_paint, only("LeftLowerArm"), rough=.9), head(H.crown, (-.14, .03, -.16), (.14, .22, .13), .0015, 6000, "cloth", 1.2, crown_paint, only("Head"), rough=.92), Part(B.bolts, (-.29, .87, -.36), (.32, 1.74, -.09), .0022, 11000, "cloth", .9, bolts_paint, bolts_who, rough=.85),
    Part(B.wood, (-.70, .05, -.12), (.70, 2.0, .11), .0021, 14000, "leather", 1.1, wood_paint, wood_who, rough=.5), Part(B.hands, (-.84, .88, -.11), (.84, 1.20, .11), .0014, 13000, "leather", 1.2, wood_paint, R.hands, rough=.5), Part(B.boots, (-.16, -.01, -.08), (.16, .36, .24), .0016, 9000, "leather", 1.1, boots_paint, R.boots, rough=.35),
    Part(B.straps, (-.24, 1.03, -.24), (.24, 1.88, .24), .0017, 7000, "leather", .9, leather_paint(PUPIL), lambda p: R.torso(p[:, 1]), rough=.5), Part(B.rack, (-.22, 1.00, -.32), (.22, 1.55, -.08), .0019, 4500, "leather", .9, leather_paint(PUPIL), only("Chest"), rough=.5), Part(B.square, (-.28, .98, -.42), (.26, 2.10, -.08), .0017, 5000, "leather", 1.0, square_paint, only("Chest"), rough=.5),
    Part(B.iron, (-.30, .78, -.02), (-.10, 1.26, .16), .0013, 5000, "metal", 1.1, iron_paint, only("Hips"), rough=.35), Part(B.brass, (-.66, .50, -.41), (.78, 1.90, .39), .0017, 17000, "metal", 1.1, brass_paint, brass_who, rough=.3), head(H.pins, (-.24, .06, -.24), (.24, .29, .16), .0012, 5000, "metal", 1.1, pins_paint, only("Head"), rough=.3),
    Part(B.thread, (-.09, 1.03, -.40), (.09, 1.17, -.25), .0013, 2500, "glow", 1.0, glow_paint, only("Chest"), rough=.9), Part(B.loose, (-.02, .56, -.47), (.06, 1.08, -.35), .0011, 800, "glow", 1.0, glow_paint, loose_who, rough=.9),
]
if __name__ == "__main__":
    fire("tailor", parts, R.bones, R.springs, dict(skin=1024, cloth=2048, leather=2048, metal=1024, glow=256), OUT, float(os.environ.get("ROUGH", 1)), os.environ.get("ONLY", "").split() or None, palette=PALETTE, height=2.24, heft=.20, girth=.50,
         slots=dict(head=["skull"], hat=["crown", "pins"], back=["bolts", "rack", "square", "thread", "loose"]), crown=dict(at=[0, H.HY + .078, H.HZ - .010], size=[.0720, .0850]), rest=[0, 1.45, -.112], room=[[-1.15, 0, -.95], [1.15, 2.70, .95]])
